use ascii_engine::CellGrid;
use haemocore::{hash2, CharLook, Rgb};
use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, DynamicImage, Frame, RgbaImage};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Duration;

pub const MAX_PHOTO_DIM: u32 = 1600;

/// Optional procedural animation effects layered on a photo ASCII wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhotoEffects {
    pub water: bool,
    pub clouds: bool,
    pub mist: bool,
    pub fall: bool,
    pub foam: bool,
    pub float: bool,
    pub rustle: bool,
}

impl PhotoEffects {
    pub fn from_name_list<'a, I>(names: I) -> Self
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut out = Self::default();
        for name in names {
            match name.trim().to_ascii_lowercase().as_str() {
                "water" => out.water = true,
                "clouds" => out.clouds = true,
                "mist" => out.mist = true,
                "fall" => out.fall = true,
                "foam" => out.foam = true,
                "float" => out.float = true,
                "rustle" => out.rustle = true,
                _ => {}
            }
        }
        out
    }

    pub fn any(self) -> bool {
        self.water
            || self.clouds
            || self.mist
            || self.fall
            || self.foam
            || self.float
            || self.rustle
    }
}

/// Static or procedurally-animated photo-to-ASCII wallpaper.
#[derive(Debug, Clone)]
pub struct PhotoWallpaper {
    image: RgbaImage,
    width: u32,
    height: u32,
}

impl PhotoWallpaper {
    /// Load an image file (PNG/JPEG/BMP/WebP/GIF) and clamp its max dimension to 1600 px.
    pub fn load_file(path: &Path) -> Result<Self, String> {
        let img = image::open(path)
            .map_err(|e| format!("Failed to open image '{}': {e}", path.display()))?;
        Ok(Self::from_dynamic(img))
    }

    /// Decode an image from in-memory bytes and clamp its max dimension to 1600 px.
    pub fn load_bytes(bytes: &[u8]) -> Result<Self, String> {
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("Failed to decode image bytes: {e}"))?;
        Ok(Self::from_dynamic(img))
    }

    /// Construct from a `DynamicImage`, resizing down if larger than 1600 px.
    pub fn from_dynamic(img: DynamicImage) -> Self {
        let resized = if img.width() > MAX_PHOTO_DIM || img.height() > MAX_PHOTO_DIM {
            img.resize(MAX_PHOTO_DIM, MAX_PHOTO_DIM, FilterType::Triangle)
        } else {
            img
        };
        let rgba = resized.to_rgba8();
        let (width, height) = rgba.dimensions();
        Self {
            image: rgba,
            width,
            height,
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Sample the photo into `grid` using aspect-ratio-preserving "cover" scaling,
    /// the chosen `CharLook`, and optional procedural effects at timestamp `time_sec`.
    pub fn render_into(
        &self,
        grid: &mut CellGrid,
        look: CharLook,
        effects: PhotoEffects,
        time_sec: f32,
    ) {
        let cols = grid.cols;
        let rows = grid.rows;
        if cols == 0 || rows == 0 || self.width == 0 || self.height == 0 {
            return;
        }

        // Typical monospace character cells are roughly twice as tall as they are wide.
        let cell_aspect = 0.5f32;
        let img_aspect = self.width as f32 / self.height as f32;
        let grid_aspect = (cols as f32 * cell_aspect) / rows as f32;

        let (u_scale, v_scale) = if grid_aspect > img_aspect {
            (1.0, img_aspect / grid_aspect)
        } else {
            (grid_aspect / img_aspect, 1.0)
        };
        let u_off = (1.0 - u_scale) * 0.5;
        let v_off = (1.0 - v_scale) * 0.5;

        grid.clear(Rgb::BLACK);

        for gy in 0..rows {
            let ny = gy as f32 / rows.max(1) as f32;
            for gx in 0..cols {
                let nx = gx as f32 / cols.max(1) as f32;

                let mut u = u_off + nx * u_scale;
                let mut v = v_off + ny * v_scale;

                // Subtle displacement effects before sampling.
                if effects.water && ny > 0.55 {
                    let depth = (ny - 0.55) / 0.45;
                    let ripple = (ny * 36.0 - time_sec * 3.2 + nx * 8.0).sin() * 0.008 * depth;
                    u += ripple;
                }
                if effects.rustle {
                    let sway = (time_sec * 2.4 + ny * 9.0 + nx * 13.0).sin() * 0.003;
                    u += sway;
                }
                if effects.float {
                    v += (time_sec * 1.1 + nx * 6.0).sin() * 0.004;
                }

                let px = (u.clamp(0.0, 0.9999) * self.width as f32) as u32;
                let py = (v.clamp(0.0, 0.9999) * self.height as f32) as u32;
                let p = self.image.get_pixel(px, py);
                let mut color = Rgb::new(p[0], p[1], p[2]);
                let alpha = p[3] as f32 / 255.0;
                if alpha < 0.05 {
                    continue;
                }

                let mut lum = color.luminance() * alpha;
                let mut ch = look.map_brightness(lum, gx, gy);

                // Additive / atmospheric procedural overlays.
                if effects.clouds && ny < 0.42 {
                    let cloud_band = (nx * 4.5 + time_sec * 0.14 + (ny * 8.0).sin() * 0.35).sin();
                    if cloud_band > 0.65 {
                        let a = (cloud_band - 0.65) * 0.9;
                        color = color.lerp(Rgb::new(225, 232, 244), a);
                        lum = (lum + a * 0.3).min(1.0);
                        ch = look.map_brightness(lum, gx, gy);
                    }
                }
                if effects.mist && ny > 0.58 {
                    let drift =
                        ((nx * 3.0 - time_sec * 0.18).sin() * 0.5 + 0.5) * (ny - 0.58) * 1.2;
                    if drift > 0.18 {
                        color = color.lerp(Rgb::new(190, 204, 218), drift.min(0.45));
                        if ch == b' ' {
                            ch = b'.';
                        }
                    }
                }
                if effects.foam && ny > 0.72 {
                    let crest = (nx * 24.0 + time_sec * 2.5 + ny * 10.0).sin();
                    if crest > 0.88 && hash2(gx as i32, gy as i32, 7) > 0.55 {
                        ch = b'~';
                        color = Rgb::new(235, 245, 255);
                    }
                }
                if effects.fall {
                    let seed = gx as i32;
                    let drop =
                        ((time_sec * 11.0 + hash2(seed, 1, 91) * rows as f32) as usize) % rows;
                    if gy == drop && hash2(seed, 2, 17) > 0.68 {
                        ch = b'\'';
                        color = color.lerp(Rgb::new(210, 225, 245), 0.7);
                    }
                }

                if ch != b' ' {
                    grid.set(gx, gy, ch, color);
                }
            }
        }
    }
}

/// Encode a sequence of RGBA frames into an animated GIF written to `writer`.
pub fn export_gif_clip_to_writer<W: Write>(
    writer: W,
    frames: &[Vec<u8>],
    width: u32,
    height: u32,
    frame_delay_ms: u32,
) -> Result<(), String> {
    if frames.is_empty() {
        return Err("Cannot export GIF clip with zero frames".into());
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "GIF dimensions overflow".to_string())?;

    let mut encoder = GifEncoder::new(writer);
    encoder
        .set_repeat(Repeat::Infinite)
        .map_err(|e| format!("Failed to set GIF repeat: {e}"))?;

    let delay =
        Delay::from_saturating_duration(Duration::from_millis(frame_delay_ms.max(10) as u64));

    for (i, raw) in frames.iter().enumerate() {
        if raw.len() != expected_len {
            return Err(format!(
                "Frame {i} has length {}, expected {expected_len} for {width}x{height} RGBA",
                raw.len()
            ));
        }
        let img = RgbaImage::from_raw(width, height, raw.clone())
            .ok_or_else(|| format!("Failed to build RGBA image for frame {i}"))?;
        let frame = Frame::from_parts(img, 0, 0, delay);
        encoder
            .encode_frame(frame)
            .map_err(|e| format!("Failed to encode GIF frame {i}: {e}"))?;
    }
    Ok(())
}

/// Encode a sequence of RGBA frames into an animated GIF file at `out_path`.
pub fn export_gif_clip(
    out_path: &Path,
    frames: &[Vec<u8>],
    width: u32,
    height: u32,
    frame_delay_ms: u32,
) -> Result<(), String> {
    let file = File::create(out_path)
        .map_err(|e| format!("Failed to create GIF file '{}': {e}", out_path.display()))?;
    export_gif_clip_to_writer(file, frames, width, height, frame_delay_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photo_ascii_conversion_populates_grid() {
        let mut img = RgbaImage::new(64, 32);
        for y in 0..32 {
            for x in 0..64 {
                let r = (x * 4) as u8;
                let g = (y * 8) as u8;
                let b = 128u8;
                img.put_pixel(x, y, image::Rgba([r, g, b, 255]));
            }
        }
        let photo = PhotoWallpaper::from_dynamic(DynamicImage::ImageRgba8(img));
        assert_eq!(photo.dimensions(), (64, 32));

        let mut grid = CellGrid::new(40, 20);
        let effects = PhotoEffects::from_name_list(["water", "clouds", "mist", "fall", "foam"]);
        assert!(effects.any());
        photo.render_into(&mut grid, CharLook::Ascii, effects, 1.5);
        assert!(grid.non_empty_count() > 200);
    }

    #[test]
    fn gif_clip_export_to_buffer() {
        let w = 8u32;
        let h = 8u32;
        let mut frame1 = Vec::with_capacity((w * h * 4) as usize);
        let mut frame2 = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            frame1.extend_from_slice(&[255, 0, 0, 255]);
            frame2.extend_from_slice(&[0, 128, 255, 255]);
        }

        let mut buf = Vec::new();
        export_gif_clip_to_writer(&mut buf, &[frame1, frame2], w, h, 100)
            .expect("GIF encoding should succeed");
        assert!(buf.starts_with(b"GIF89a") || buf.starts_with(b"GIF87a"));
        assert!(buf.len() > 20);
    }
}
