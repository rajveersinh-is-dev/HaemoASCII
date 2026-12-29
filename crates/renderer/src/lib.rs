use ascii_engine::{CellGrid, GlyphAtlas, ATLAS_COLS, ATLAS_ROWS, GLYPH_H, GLYPH_W};
use bytemuck::{Pod, Zeroable};
use haemocore::{PostEffects, Rgb};
use std::num::NonZeroU64;

const WGSL_SHADER: &str = include_str!("shader.wgsl");

/// Packed GPU cell (8 bytes per cell, matching `shader.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct GpuCell {
    pub char_idx: u32,
    pub fg_rgba: u32,
}

/// Uniform buffer matching `Uniforms` in `shader.wgsl` (80 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
pub struct Uniforms {
    /// `(cols, rows, atlas_cols, atlas_rows)`
    pub grid: [f32; 4],
    /// `(glyph_w, glyph_h, time, glow)`
    pub cell: [f32; 4],
    /// `(bg_r, bg_g, bg_b, 1.0)`
    pub bg_color: [f32; 4],
    /// `(scan, curve, chroma, vignette)`
    pub fx_a: [f32; 4],
    /// `(grain, glitch, res_x, res_y)`
    pub fx_b: [f32; 4],
}

/// Pack a `CellGrid` into a reusable `Vec<GpuCell>` with zero allocations in steady state.
pub fn pack_grid(grid: &CellGrid, out: &mut Vec<GpuCell>) {
    let total = grid.cols * grid.rows;
    out.resize(total, GpuCell::default());
    for i in 0..total {
        let ch = grid.chars[i];
        let char_idx = if (33..=126).contains(&ch) {
            (ch - 32) as u32
        } else {
            0
        };
        let a = (grid.alpha[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        out[i] = GpuCell {
            char_idx,
            fg_rgba: grid.fg[i].to_u32_rgba(a),
        };
    }
}

/// Single-draw-call `wgpu` ASCII renderer.
pub struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    cell_buf: wgpu::Buffer,
    cell_capacity: usize,
    atlas_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    bind_group: wgpu::BindGroup,
    packed: Vec<GpuCell>,
    target_format: wgpu::TextureFormat,
}

impl GpuRenderer {
    /// Initialize a `wgpu` single-draw-call renderer for an existing `Device`/`Queue` (e.g. from `eframe`).
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let atlas = GlyphAtlas::new();
        let atlas_w = atlas.width as u32;
        let atlas_h = atlas.height as u32;
        let atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("HaemoASCII Glyph Atlas"),
            size: wgpu::Extent3d {
                width: atlas_w,
                height: atlas_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas.atlas_pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(atlas_w),
                rows_per_image: Some(atlas_h),
            },
            wgpu::Extent3d {
                width: atlas_w,
                height: atlas_h,
                depth_or_array_layers: 1,
            },
        );
        let atlas_view = atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("HaemoASCII Atlas Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HaemoASCII Uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let initial_cells = 120 * 40;
        let cell_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HaemoASCII Cell Buffer"),
            size: (initial_cells * std::mem::size_of::<GpuCell>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HaemoASCII BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(std::mem::size_of::<Uniforms>() as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let bind_group = Self::make_bind_group(
            &device,
            &bind_group_layout,
            &uniform_buf,
            &cell_buf,
            &atlas_view,
            &sampler,
        );

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("HaemoASCII WGSL"),
            source: wgpu::ShaderSource::Wgsl(WGSL_SHADER.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HaemoASCII Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HaemoASCII Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Self {
            device,
            queue,
            pipeline,
            bind_group_layout,
            uniform_buf,
            cell_buf,
            cell_capacity: initial_cells,
            atlas_view,
            sampler,
            bind_group,
            packed: Vec::with_capacity(initial_cells),
            target_format,
        }
    }

    /// Create a headless `GpuRenderer` for offscreen GPU benchmarking/rendering.
    pub fn new_headless() -> Option<Self> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))?;
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("HaemoASCII Headless"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .ok()?;
        Some(Self::new(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ))
    }

    fn make_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform_buf: &wgpu::Buffer,
        cell_buf: &wgpu::Buffer,
        atlas_view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HaemoASCII Bind Group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: cell_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    /// Upload cell data & uniforms and record the single fullscreen-triangle draw call.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_frame(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        grid: &CellGrid,
        effects: PostEffects,
        time: f32,
        width: u32,
        height: u32,
    ) {
        pack_grid(grid, &mut self.packed);
        if self.packed.len() > self.cell_capacity {
            let new_cap = self.packed.len().next_power_of_two();
            self.cell_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("HaemoASCII Cell Buffer"),
                size: (new_cap * std::mem::size_of::<GpuCell>()) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.cell_capacity = new_cap;
            self.bind_group = Self::make_bind_group(
                &self.device,
                &self.bind_group_layout,
                &self.uniform_buf,
                &self.cell_buf,
                &self.atlas_view,
                &self.sampler,
            );
        }

        let fx = effects.clamped();
        let bg = grid.bg.to_f32_array();
        let uniforms = Uniforms {
            grid: [
                grid.cols as f32,
                grid.rows as f32,
                ATLAS_COLS as f32,
                ATLAS_ROWS as f32,
            ],
            cell: [GLYPH_W as f32, GLYPH_H as f32, time, fx.glow],
            bg_color: [bg[0], bg[1], bg[2], 1.0],
            fx_a: [fx.scan, fx.curve, fx.chroma, fx.vignette],
            fx_b: [fx.grain, fx.glitch, width as f32, height as f32],
        };
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        self.queue
            .write_buffer(&self.cell_buf, 0, bytemuck::cast_slice(&self.packed));

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("HaemoASCII Single-Draw Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Fast headless CPU software rasterizer fallback for CI, screenshots, GIF export, and preview cards.
#[derive(Debug, Clone)]
pub struct CpuRasterizer {
    /// Reused RGBA pixel buffer.
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    atlas: GlyphAtlas,
    /// Pre-scaled glyph coverage (`0..=255`) for ASCII `32..=126`, laid out as
    /// `[glyph_idx * glyph_stride + py * cw + px]`.
    scaled_glyphs: Vec<u8>,
    glyph_stride: usize,
    cached_cell_w: u32,
    cached_cell_h: u32,
    /// Precomputed fixed-point (`0..=256`) scanline * vignette multipliers per pixel.
    /// Empty when vignette is disabled (`fx.vignette <= 0.001`).
    fx_lut: Vec<u16>,
    cached_fx_w: u32,
    cached_fx_h: u32,
    cached_scan_bits: u32,
    cached_vig_bits: u32,
    /// Cached single-row background RGBA bytes for fast blank-row fills when effects are off.
    bg_row: Vec<u8>,
    cached_bg: Rgb,
    cached_bg_w: u32,
}

const ASCII_FIRST: u8 = 32;
const ASCII_LAST: u8 = 126;
const ASCII_COUNT: usize = (ASCII_LAST - ASCII_FIRST + 1) as usize;

impl Default for CpuRasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuRasterizer {
    pub fn new() -> Self {
        Self {
            rgba: Vec::new(),
            width: 0,
            height: 0,
            atlas: GlyphAtlas::new(),
            scaled_glyphs: Vec::new(),
            glyph_stride: 0,
            cached_cell_w: 0,
            cached_cell_h: 0,
            fx_lut: Vec::new(),
            cached_fx_w: 0,
            cached_fx_h: 0,
            cached_scan_bits: 0,
            cached_vig_bits: 0,
            bg_row: Vec::new(),
            cached_bg: Rgb::BLACK,
            cached_bg_w: 0,
        }
    }

    /// Ensure `self.scaled_glyphs` matches `(cw, ch)` for printable ASCII `32..=126`.
    fn ensure_glyph_cache(&mut self, cw: u32, ch: u32) {
        if self.cached_cell_w == cw && self.cached_cell_h == ch && !self.scaled_glyphs.is_empty() {
            return;
        }
        let cw_u = cw as usize;
        let ch_u = ch as usize;
        let stride = cw_u * ch_u;
        self.scaled_glyphs.resize(ASCII_COUNT * stride, 0);
        self.glyph_stride = stride;
        self.cached_cell_w = cw;
        self.cached_cell_h = ch;

        let atlas_w = self.atlas.width;
        let atlas_px = &self.atlas.atlas_pixels;

        for code in ASCII_FIRST..=ASCII_LAST {
            let idx = (code - ASCII_FIRST) as usize;
            let cell_col = idx % ATLAS_COLS;
            let cell_row = idx / ATLAS_COLS;
            let base_ax = cell_col * GLYPH_W;
            let base_ay = cell_row * GLYPH_H;
            let glyph_base = idx * stride;

            for py in 0..ch_u {
                let gy = (py * GLYPH_H) / ch_u;
                let ay = base_ay + gy;
                let row_atlas_off = ay * atlas_w + base_ax;
                let row_dst_off = glyph_base + py * cw_u;
                for px in 0..cw_u {
                    let gx = (px * GLYPH_W) / cw_u;
                    self.scaled_glyphs[row_dst_off + px] = atlas_px[row_atlas_off + gx];
                }
            }
        }
    }

    /// Ensure `self.fx_lut` holds precomputed `0..=256` vignette * scanline multipliers
    /// when vignette is enabled. Returns `true` if `self.fx_lut` is active for this frame.
    fn ensure_fx_lut(&mut self, w: u32, h: u32, scan: f32, vignette: f32) -> bool {
        let has_vig = vignette > 0.001;
        let has_scan = scan > 0.001;
        if !has_vig {
            return false;
        }
        let scan_bits = if has_scan { scan.to_bits() } else { 0 };
        let vig_bits = vignette.to_bits();
        if self.cached_fx_w == w
            && self.cached_fx_h == h
            && self.cached_scan_bits == scan_bits
            && self.cached_vig_bits == vig_bits
            && self.fx_lut.len() == (w * h) as usize
        {
            return true;
        }

        let w_u = w as usize;
        let h_u = h as usize;
        let total = w_u * h_u;
        self.fx_lut.resize(total, 256);
        self.cached_fx_w = w;
        self.cached_fx_h = h;
        self.cached_scan_bits = scan_bits;
        self.cached_vig_bits = vig_bits;

        let inv_w = 1.0 / w.max(1) as f32;
        let inv_h = 1.0 / h.max(1) as f32;
        let scan_odd_f = if has_scan { 1.0 - scan * 0.28 } else { 1.0 };

        for y in 0..h_u {
            let scan_mul = if y & 1 == 1 { scan_odd_f } else { 1.0 };
            let ny = y as f32 * inv_h - 0.5;
            let ny2 = ny * ny;
            let row_off = y * w_u;
            for x in 0..w_u {
                let nx = x as f32 * inv_w - 0.5;
                let d = (nx * nx + ny2).sqrt();
                let v = ((d - 0.35) / 0.55).clamp(0.0, 1.0);
                let vig = 1.0 - v * vignette * 0.55;
                self.fx_lut[row_off + x] =
                    ((scan_mul * vig).clamp(0.0, 1.0) * 256.0).round() as u16;
            }
        }
        true
    }

    /// Ensure `self.bg_row` contains `w` RGBA pixels filled with `(bg.r, bg.g, bg.b, 255)`.
    fn ensure_bg_row(&mut self, w: u32, bg: Rgb) {
        let target_len = (w as usize) * 4;
        if self.cached_bg_w == w && self.cached_bg == bg && self.bg_row.len() == target_len {
            return;
        }
        self.bg_row.resize(target_len, 255);
        for px in self.bg_row.as_chunks_mut::<4>().0 {
            px[0] = bg.r;
            px[1] = bg.g;
            px[2] = bg.b;
            px[3] = 255;
        }
        self.cached_bg = bg;
        self.cached_bg_w = w;
    }

    /// Rasterize `grid` into `self.rgba` at exact `cols * cell_w` × `rows * cell_h` pixels.
    pub fn rasterize(
        &mut self,
        grid: &CellGrid,
        cell_w: u32,
        cell_h: u32,
        effects: PostEffects,
    ) -> &[u8] {
        let cw = cell_w.max(1);
        let ch = cell_h.max(1);
        let cw_u = cw as usize;
        let ch_u = ch as usize;
        let w = (grid.cols as u32) * cw;
        let h = (grid.rows as u32) * ch;
        let w_u = w as usize;
        let row_bytes = w_u * 4;
        self.width = w;
        self.height = h;
        self.rgba.resize(row_bytes * (h as usize), 255);

        let bg = grid.bg;
        let fx = effects.clamped();
        let has_scan = fx.scan > 0.001;
        let glow_enabled = fx.glow > 0.01;
        let glow_k = (fx.glow * 0.22 * 256.0).round() as u32;
        let scan_odd_q = if has_scan {
            ((1.0 - fx.scan * 0.28).clamp(0.0, 1.0) * 256.0).round() as u32
        } else {
            256
        };

        self.ensure_glyph_cache(cw, ch);
        let use_fx_lut = self.ensure_fx_lut(w, h, fx.scan, fx.vignette);
        if !use_fx_lut && !has_scan {
            self.ensure_bg_row(w, bg);
        }

        let bg_r = bg.r as u32;
        let bg_g = bg.g as u32;
        let bg_b = bg.b as u32;
        let bg_odd_r = ((bg_r * scan_odd_q) >> 8) as u8;
        let bg_odd_g = ((bg_g * scan_odd_q) >> 8) as u8;
        let bg_odd_b = ((bg_b * scan_odd_q) >> 8) as u8;

        let cols = grid.cols;
        let stride = self.glyph_stride;
        let glyphs = &self.scaled_glyphs;
        let fx_lut = &self.fx_lut;
        let bg_row = &self.bg_row;
        let q_idx_fallback = (b'?' - ASCII_FIRST) as usize;

        for row in 0..grid.rows {
            let cell_row_off = row * cols;
            let row_chars = &grid.chars[cell_row_off..cell_row_off + cols];
            let row_fg = &grid.fg[cell_row_off..cell_row_off + cols];
            let row_alpha = &grid.alpha[cell_row_off..cell_row_off + cols];
            let y0 = row * ch_u;

            // Fast check for completely blank rows when vignette is disabled.
            if !use_fx_lut
                && row_chars
                    .iter()
                    .zip(row_alpha.iter())
                    .all(|(&g, &a)| g <= b' ' || a <= 0.001)
            {
                for py in 0..ch_u {
                    let y = y0 + py;
                    let dst_off = y * row_bytes;
                    let dst = &mut self.rgba[dst_off..dst_off + row_bytes];
                    if !has_scan {
                        dst.copy_from_slice(bg_row);
                    } else if y & 1 == 1 {
                        for px in dst.as_chunks_mut::<4>().0 {
                            px[0] = bg_odd_r;
                            px[1] = bg_odd_g;
                            px[2] = bg_odd_b;
                            px[3] = 255;
                        }
                    } else {
                        for px in dst.as_chunks_mut::<4>().0 {
                            px[0] = bg.r;
                            px[1] = bg.g;
                            px[2] = bg.b;
                            px[3] = 255;
                        }
                    }
                }
                continue;
            }

            // Sequential row-major output: row -> py -> col -> px.
            for py in 0..ch_u {
                let y = y0 + py;
                let dst_off = y * row_bytes;
                let dst_row = &mut self.rgba[dst_off..dst_off + row_bytes];
                let glyph_py_off = py * cw_u;
                let is_odd = y & 1 == 1;
                let scan_q = if has_scan && is_odd { scan_odd_q } else { 256 };
                let (flat_bg_r, flat_bg_g, flat_bg_b) = if has_scan && is_odd {
                    (bg_odd_r, bg_odd_g, bg_odd_b)
                } else {
                    (bg.r, bg.g, bg.b)
                };

                if use_fx_lut {
                    let lut_row = &fx_lut[y * w_u..y * w_u + w_u];
                    for col in 0..cols {
                        let glyph = row_chars[col];
                        let a = row_alpha[col];
                        let x0 = col * cw_u;
                        let dst_cell = &mut dst_row[x0 * 4..(x0 + cw_u) * 4];
                        let lut_cell = &lut_row[x0..x0 + cw_u];

                        if glyph <= b' ' || a <= 0.001 {
                            for (px_out, &mul16) in dst_cell
                                .as_chunks_mut::<4>()
                                .0
                                .iter_mut()
                                .zip(lut_cell.iter())
                            {
                                let mul = mul16 as u32;
                                px_out[0] = ((bg_r * mul) >> 8) as u8;
                                px_out[1] = ((bg_g * mul) >> 8) as u8;
                                px_out[2] = ((bg_b * mul) >> 8) as u8;
                                px_out[3] = 255;
                            }
                            continue;
                        }

                        let g_idx = if glyph <= ASCII_LAST {
                            (glyph - ASCII_FIRST) as usize
                        } else {
                            q_idx_fallback
                        };
                        let cov_row = &glyphs
                            [g_idx * stride + glyph_py_off..g_idx * stride + glyph_py_off + cw_u];
                        let alpha_q = (a.clamp(0.0, 1.0) * 256.0).round() as u32;
                        let fg = row_fg[col];
                        let fg_r = fg.r as u32;
                        let fg_g = fg.g as u32;
                        let fg_b = fg.b as u32;

                        for ((px_out, &ink_u8), &mul16) in dst_cell
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .zip(cov_row.iter())
                            .zip(lut_cell.iter())
                        {
                            let ink = ink_u8 as u32;
                            let (mut r, mut g, mut b) = if ink == 0 {
                                (bg_r, bg_g, bg_b)
                            } else {
                                let cov = (ink * alpha_q) >> 8;
                                let inv = 256 - cov;
                                let mut rr = (bg_r * inv + fg_r * cov) >> 8;
                                let mut gg = (bg_g * inv + fg_g * cov) >> 8;
                                let mut bb = (bg_b * inv + fg_b * cov) >> 8;
                                if glow_enabled && ink > 20 {
                                    let g_amt = (ink * glow_k) >> 8;
                                    rr = (rr + ((fg_r * g_amt) >> 8)).min(255);
                                    gg = (gg + ((fg_g * g_amt) >> 8)).min(255);
                                    bb = (bb + ((fg_b * g_amt) >> 8)).min(255);
                                }
                                (rr, gg, bb)
                            };
                            let mul = mul16 as u32;
                            r = (r * mul) >> 8;
                            g = (g * mul) >> 8;
                            b = (b * mul) >> 8;
                            px_out[0] = r as u8;
                            px_out[1] = g as u8;
                            px_out[2] = b as u8;
                            px_out[3] = 255;
                        }
                    }
                } else {
                    for col in 0..cols {
                        let glyph = row_chars[col];
                        let a = row_alpha[col];
                        let x0 = col * cw_u;
                        let dst_cell = &mut dst_row[x0 * 4..(x0 + cw_u) * 4];

                        if glyph <= b' ' || a <= 0.001 {
                            for px_out in dst_cell.as_chunks_mut::<4>().0 {
                                px_out[0] = flat_bg_r;
                                px_out[1] = flat_bg_g;
                                px_out[2] = flat_bg_b;
                                px_out[3] = 255;
                            }
                            continue;
                        }

                        let g_idx = if glyph <= ASCII_LAST {
                            (glyph - ASCII_FIRST) as usize
                        } else {
                            q_idx_fallback
                        };
                        let cov_row = &glyphs
                            [g_idx * stride + glyph_py_off..g_idx * stride + glyph_py_off + cw_u];
                        let alpha_q = (a.clamp(0.0, 1.0) * 256.0).round() as u32;
                        let fg = row_fg[col];
                        let fg_r = fg.r as u32;
                        let fg_g = fg.g as u32;
                        let fg_b = fg.b as u32;

                        for (px_out, &ink_u8) in dst_cell
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .zip(cov_row.iter())
                        {
                            let ink = ink_u8 as u32;
                            if ink == 0 {
                                px_out[0] = flat_bg_r;
                                px_out[1] = flat_bg_g;
                                px_out[2] = flat_bg_b;
                                px_out[3] = 255;
                            } else {
                                let cov = (ink * alpha_q) >> 8;
                                let inv = 256 - cov;
                                let mut r = (bg_r * inv + fg_r * cov) >> 8;
                                let mut g = (bg_g * inv + fg_g * cov) >> 8;
                                let mut b = (bg_b * inv + fg_b * cov) >> 8;
                                if glow_enabled && ink > 20 {
                                    let g_amt = (ink * glow_k) >> 8;
                                    r = (r + ((fg_r * g_amt) >> 8)).min(255);
                                    g = (g + ((fg_g * g_amt) >> 8)).min(255);
                                    b = (b + ((fg_b * g_amt) >> 8)).min(255);
                                }
                                if has_scan && is_odd {
                                    r = (r * scan_q) >> 8;
                                    g = (g * scan_q) >> 8;
                                    b = (b * scan_q) >> 8;
                                }
                                px_out[0] = r as u8;
                                px_out[1] = g as u8;
                                px_out[2] = b as u8;
                                px_out[3] = 255;
                            }
                        }
                    }
                }
            }
        }
        &self.rgba
    }

    /// Save the last rasterized frame as a PNG file.
    pub fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        let img = image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .ok_or_else(|| "Invalid RGBA buffer dimensions".to_string())?;
        img.save(path).map_err(|e| format!("PNG save error: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_rasterizer_produces_valid_buffer() {
        let mut grid = CellGrid::new(16, 6);
        grid.put_centered(2, "HaemoASCII", Rgb::from_hex("#37ff6b").unwrap());
        let mut rast = CpuRasterizer::new();
        let px = rast.rasterize(&grid, 6, 10, PostEffects::default());
        assert_eq!(px.len(), (16 * 6 * 6 * 10 * 4) as usize);
        assert!(px.iter().any(|&v| v > 10));
    }

    #[test]
    fn pack_grid_maps_ascii_range() {
        let mut grid = CellGrid::new(4, 1);
        grid.set(0, 0, b' ', Rgb::WHITE);
        grid.set(1, 0, b'!', Rgb::WHITE);
        grid.set(2, 0, b'A', Rgb::from_hex("#ffb020").unwrap());
        let mut packed = Vec::new();
        pack_grid(&grid, &mut packed);
        assert_eq!(packed[0].char_idx, 0);
        assert_eq!(packed[1].char_idx, 1);
        assert_eq!(packed[2].char_idx, (b'A' - 32) as u32);
    }

    #[test]
    fn scaled_glyph_cache_matches_atlas_and_rebuilds_on_resize() {
        let mut rast = CpuRasterizer::new();
        let atlas = GlyphAtlas::new();

        for (cw, ch) in [(6u32, 10u32), (8u32, 12u32)] {
            rast.ensure_glyph_cache(cw, ch);
            assert_eq!(rast.cached_cell_w, cw);
            assert_eq!(rast.cached_cell_h, ch);
            assert_eq!(rast.glyph_stride, (cw * ch) as usize);
            assert_eq!(rast.scaled_glyphs.len(), ASCII_COUNT * rast.glyph_stride);

            for code in ASCII_FIRST..=ASCII_LAST {
                let g_idx = (code - ASCII_FIRST) as usize;
                let base = g_idx * rast.glyph_stride;
                for py in 0..ch as usize {
                    let gy = (py * GLYPH_H) / ch as usize;
                    for px in 0..cw as usize {
                        let gx = (px * GLYPH_W) / cw as usize;
                        let expected = (atlas.sample_glyph(code, gx, gy) * 255.0).round() as u8;
                        assert_eq!(
                            rast.scaled_glyphs[base + py * cw as usize + px],
                            expected,
                            "Mismatch for glyph {code} at ({px},{py}) in {cw}x{ch}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn blank_cell_fast_path_matches_expected_bg_and_effects() {
        let bg = Rgb::new(20, 40, 80);
        let mut grid = CellGrid::new(4, 2);
        grid.clear(bg);
        // Set one cell to a visible glyph with alpha=0 so it also takes the blank fast path.
        grid.set(1, 0, b'#', Rgb::WHITE);
        grid.alpha[1] = 0.0;

        let mut rast = CpuRasterizer::new();
        let no_fx = PostEffects {
            scan: 0.0,
            curve: 0.0,
            chroma: 0.0,
            vignette: 0.0,
            glow: 0.0,
            grain: 0.0,
            glitch: 0.0,
        };
        let px = rast.rasterize(&grid, 6, 10, no_fx);
        for chunk in px.as_chunks::<4>().0 {
            assert_eq!(chunk, &[bg.r, bg.g, bg.b, 255]);
        }

        // With scanline only, odd rows should be darkened and even rows exact bg.
        let scan_fx = PostEffects { scan: 0.5, ..no_fx };
        rast.rasterize(&grid, 6, 10, scan_fx);
        let w = rast.width as usize;
        let scan_odd_q = ((1.0 - 0.5 * 0.28) * 256.0f32).round() as u32;
        let exp_odd = [
            ((bg.r as u32 * scan_odd_q) >> 8) as u8,
            ((bg.g as u32 * scan_odd_q) >> 8) as u8,
            ((bg.b as u32 * scan_odd_q) >> 8) as u8,
            255,
        ];
        for y in 0..rast.height as usize {
            let off = y * w * 4;
            let expected = if y & 1 == 1 {
                exp_odd
            } else {
                [bg.r, bg.g, bg.b, 255]
            };
            assert_eq!(&rast.rgba[off..off + 4], &expected);
        }

        // With vignette + glow on a cell containing a glyph, empty margin pixels stay pure bg * vig (no box halo).
        let mut lit = CellGrid::new(4, 2);
        lit.clear(bg);
        lit.set(2, 1, b'I', Rgb::new(255, 255, 255));
        let vig_fx = PostEffects {
            scan: 0.0,
            vignette: 0.6,
            glow: 1.0,
            ..no_fx
        };
        rast.rasterize(&lit, 6, 10, vig_fx);
        let w = rast.width as usize;
        // Top-left corner of cell (2, 1) has zero ink in the scaled glyph atlas.
        let corner_x = 2 * 6;
        let corner_y = 10;
        let lut_mul = rast.fx_lut[corner_y * w + corner_x] as u32;
        let off = (corner_y * w + corner_x) * 4;
        assert_eq!(rast.rgba[off], ((bg.r as u32 * lut_mul) >> 8) as u8);
        assert_eq!(rast.rgba[off + 1], ((bg.g as u32 * lut_mul) >> 8) as u8);
        assert_eq!(rast.rgba[off + 2], ((bg.b as u32 * lut_mul) >> 8) as u8);
    }
}
