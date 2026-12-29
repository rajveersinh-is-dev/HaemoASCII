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
}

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
        }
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
        let w = (grid.cols as u32) * cw;
        let h = (grid.rows as u32) * ch;
        self.width = w;
        self.height = h;
        self.rgba.resize((w * h * 4) as usize, 255);

        let bg = grid.bg;
        let fx = effects.clamped();
        let inv_w = 1.0 / w.max(1) as f32;
        let inv_h = 1.0 / h.max(1) as f32;

        for row in 0..grid.rows {
            let y0 = (row as u32) * ch;
            for col in 0..grid.cols {
                let idx = row * grid.cols + col;
                let glyph = grid.chars[idx];
                let fg = grid.fg[idx];
                let a = grid.alpha[idx].clamp(0.0, 1.0);
                let x0 = (col as u32) * cw;

                for py in 0..ch {
                    let y = y0 + py;
                    let gy = ((py as usize) * GLYPH_H) / (ch as usize);
                    let scan_mul = if fx.scan > 0.001 && (y & 1 == 1) {
                        1.0 - fx.scan * 0.28
                    } else {
                        1.0
                    };
                    let ny = y as f32 * inv_h - 0.5;

                    for px in 0..cw {
                        let x = x0 + px;
                        let out_c = if glyph > b' ' && a > 0.001 {
                            let gx = ((px as usize) * GLYPH_W) / (cw as usize);
                            let ink = self.atlas.sample_glyph(glyph, gx, gy);
                            let blended = bg.lerp(fg, (ink * a).clamp(0.0, 1.0));
                            if fx.glow > 0.01 && ink > 0.08 {
                                let glow_f = fx.glow * 0.22 * ink;
                                Rgb::new(
                                    (blended.r as f32 + fg.r as f32 * glow_f).min(255.0) as u8,
                                    (blended.g as f32 + fg.g as f32 * glow_f).min(255.0) as u8,
                                    (blended.b as f32 + fg.b as f32 * glow_f).min(255.0) as u8,
                                )
                            } else {
                                blended
                            }
                        } else {
                            bg
                        };

                        let vig = if fx.vignette > 0.001 {
                            let nx = x as f32 * inv_w - 0.5;
                            let d = (nx * nx + ny * ny).sqrt();
                            let v = ((d - 0.35) / 0.55).clamp(0.0, 1.0);
                            1.0 - v * fx.vignette * 0.55
                        } else {
                            1.0
                        };

                        let mul = scan_mul * vig;
                        let off = ((y * w + x) * 4) as usize;
                        self.rgba[off] = (out_c.r as f32 * mul).clamp(0.0, 255.0) as u8;
                        self.rgba[off + 1] = (out_c.g as f32 * mul).clamp(0.0, 255.0) as u8;
                        self.rgba[off + 2] = (out_c.b as f32 * mul).clamp(0.0, 255.0) as u8;
                        self.rgba[off + 3] = 255;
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
}
