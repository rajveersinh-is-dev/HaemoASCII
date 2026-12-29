// Single-draw-call GPU ASCII cell renderer with 6 post-processing effects + glow.
// Renders an entire screen from a packed cell buffer (2 x u32 per cell: char_idx, fg_rgba)
// and an R8 precomputed glyph atlas texture.

struct Uniforms {
    // grid.x = cols, grid.y = rows, grid.z = atlas_cols, grid.w = atlas_rows
    grid: vec4<f32>,
    // cell.x = glyph_w, cell.y = glyph_h, cell.z = time, cell.w = glow
    cell: vec4<f32>,
    // bg_color.rgb = background RGB (0..1), bg_color.a = unused
    bg_color: vec4<f32>,
    // fx_a = (scan, curve, chroma, vignette)
    fx_a: vec4<f32>,
    // fx_b = (grain, glitch, resolution_x, resolution_y)
    fx_b: vec4<f32>,
};

struct Cell {
    char_idx: u32,
    fg_rgba: u32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var atlas_tex: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    // Fullscreen triangle covering [-1, 1] x [-1, 1]
    var out: VsOut;
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    out.uv = vec2<f32>(x, y);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    return out;
}

fn unpack_rgba(c: u32) -> vec4<f32> {
    let r = f32(c & 0xffu) / 255.0;
    let g = f32((c >> 8u) & 0xffu) / 255.0;
    let b = f32((c >> 16u) & 0xffu) / 255.0;
    let a = f32((c >> 24u) & 0xffu) / 255.0;
    return vec4<f32>(r, g, b, a);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn sample_ascii(uv: vec2<f32>) -> vec3<f32> {
    let cols = u.grid.x;
    let rows = u.grid.y;
    if (uv.x < 0.0 || uv.x >= 1.0 || uv.y < 0.0 || uv.y >= 1.0) {
        return vec3<f32>(0.0);
    }
    let gx = uv.x * cols;
    let gy = uv.y * rows;
    let col = u32(clamp(floor(gx), 0.0, cols - 1.0));
    let row = u32(clamp(floor(gy), 0.0, rows - 1.0));
    let cell_uv = vec2<f32>(fract(gx), fract(gy));

    let idx = row * u32(cols) + col;
    let c = cells[idx];
    let fg = unpack_rgba(c.fg_rgba);
    let bg = u.bg_color.rgb;

    if (c.char_idx == 0u || fg.a <= 0.001) {
        return bg;
    }

    let atlas_cols = u.grid.z;
    let atlas_rows = u.grid.w;
    let ac = f32(c.char_idx % u32(atlas_cols));
    let ar = f32(c.char_idx / u32(atlas_cols));
    let a_uv = (vec2<f32>(ac, ar) + cell_uv) / vec2<f32>(atlas_cols, atlas_rows);
    let ink = textureSampleLevel(atlas_tex, atlas_sampler, a_uv, 0.0).r;

    let glow_amt = u.cell.w;
    let glow_halo = glow_amt * 0.22 * ink * length(fg.rgb);
    let color = mix(bg, fg.rgb, clamp(ink * fg.a, 0.0, 1.0)) + fg.rgb * glow_halo;
    return color;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var uv = in.uv;
    let scan = u.fx_a.x;
    let curve = u.fx_a.y;
    let chroma = u.fx_a.z;
    let vignette = u.fx_a.w;
    let grain = u.fx_b.x;
    let glitch = u.fx_b.y;
    let time = u.cell.z;

    // 1. CRT curvature
    if (curve > 0.001) {
        let centered = uv * 2.0 - 1.0;
        let offset = centered.yx * centered.yx * (curve * 0.18);
        uv = centered + centered * offset;
        uv = uv * 0.5 + 0.5;
    }

    // 2. Glitch horizontal slice jitter
    if (glitch > 0.001) {
        let band = floor(uv.y * 28.0 + floor(time * 12.0));
        let rnd = hash21(vec2<f32>(band, floor(time * 8.0)));
        if (rnd > 1.0 - glitch * 0.25) {
            uv.x += (rnd - 0.5) * glitch * 0.06;
        }
    }

    // 3. Chromatic aberration
    var col = sample_ascii(uv);
    if (chroma > 0.001) {
        let shift = (uv - 0.5) * (chroma * 0.012);
        let r = sample_ascii(uv + shift).r;
        let b = sample_ascii(uv - shift).b;
        col = vec3<f32>(r, col.g, b);
    }

    // 4. Scanlines
    if (scan > 0.001) {
        let s = 0.5 + 0.5 * sin(uv.y * u.fx_b.w * 1.5707963);
        col *= 1.0 - scan * 0.35 * (1.0 - s);
    }

    // 5. Film grain
    if (grain > 0.001) {
        let g = (hash21(uv * u.fx_b.zw + time * 17.0) - 0.5) * grain * 0.14;
        col += vec3<f32>(g);
    }

    // 6. Vignette
    if (vignette > 0.001) {
        let d = distance(uv, vec2<f32>(0.5));
        let v = smoothstep(0.35, 0.92, d);
        col *= 1.0 - v * vignette * 0.65;
    }

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
