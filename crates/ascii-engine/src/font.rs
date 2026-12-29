use crate::grid::CellGrid;
use haemocore::Rgb;

/// Width of each glyph cell in the baked R8 bitmap atlas.
pub const GLYPH_W: usize = 8;
/// Height of each glyph cell in the baked R8 bitmap atlas.
pub const GLYPH_H: usize = 12;
/// Number of glyphs per row in the atlas texture.
pub const ATLAS_COLS: usize = 16;
/// Number of glyph rows in the atlas texture (16 * 6 = 96 slots for 95 printable ASCII glyphs).
pub const ATLAS_ROWS: usize = 6;
/// First printable ASCII code point included in the atlas.
pub const FIRST_ASCII: u8 = 32;
/// Last printable ASCII code point included in the atlas.
pub const LAST_ASCII: u8 = 126;
/// Total number of printable ASCII glyphs (`32..=126`).
pub const GLYPH_COUNT: usize = (LAST_ASCII - FIRST_ASCII + 1) as usize;

/// Pure-Rust R8 monochrome bitmap glyph atlas covering printable ASCII `32..=126`.
#[derive(Debug, Clone)]
pub struct GlyphAtlas {
    pub width: usize,
    pub height: usize,
    pub atlas_pixels: Vec<u8>,
}

impl Default for GlyphAtlas {
    fn default() -> Self {
        Self::new()
    }
}

impl GlyphAtlas {
    /// Build the 8x12 R8 atlas from the embedded crisp 5x7 terminal font.
    pub fn new() -> Self {
        let width = ATLAS_COLS * GLYPH_W;
        let height = ATLAS_ROWS * GLYPH_H;
        let mut pixels = vec![0u8; width * height];

        for code in FIRST_ASCII..=LAST_ASCII {
            let idx = (code - FIRST_ASCII) as usize;
            let cell_col = idx % ATLAS_COLS;
            let cell_row = idx / ATLAS_COLS;
            let base_x = cell_col * GLYPH_W;
            let base_y = cell_row * GLYPH_H;
            let rows_5x7 = glyph_5x7(code);

            // Center 5x7 bitmap scaled cleanly into 8x12:
            // Horizontal: map 0..5 -> 1..7 (1px margin on left, 1px on right, subtle fill)
            // Vertical: map 0..7 -> 2..10 (2px ascender margin, 2px descender margin)
            for py in 0..GLYPH_H {
                for px in 0..GLYPH_W {
                    let cov = sample_5x7_to_8x12(&rows_5x7, px, py);
                    let val = (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
                    pixels[(base_y + py) * width + (base_x + px)] = val;
                }
            }
        }

        Self {
            width,
            height,
            atlas_pixels: pixels,
        }
    }

    /// Normalized coverage (`0.0..=1.0`) for character `ch` at pixel `(px, py)` in `0..GLYPH_W`, `0..GLYPH_H`.
    #[inline]
    pub fn sample_glyph(&self, ch: u8, px: usize, py: usize) -> f32 {
        if px >= GLYPH_W || py >= GLYPH_H {
            return 0.0;
        }
        let code = if (FIRST_ASCII..=LAST_ASCII).contains(&ch) {
            ch
        } else {
            b'?'
        };
        let idx = (code - FIRST_ASCII) as usize;
        let cell_col = idx % ATLAS_COLS;
        let cell_row = idx / ATLAS_COLS;
        let ax = cell_col * GLYPH_W + px;
        let ay = cell_row * GLYPH_H + py;
        self.atlas_pixels[ay * self.width + ax] as f32 / 255.0
    }

    /// Normalized UV rectangle `(u0, v0, u1, v1)` for a printable ASCII byte.
    #[inline]
    pub fn glyph_uv(&self, ch: u8) -> (f32, f32, f32, f32) {
        let code = if (FIRST_ASCII..=LAST_ASCII).contains(&ch) {
            ch
        } else {
            b'?'
        };
        let idx = (code - FIRST_ASCII) as usize;
        let cell_col = idx % ATLAS_COLS;
        let cell_row = idx / ATLAS_COLS;
        let inv_w = 1.0 / ATLAS_COLS as f32;
        let inv_h = 1.0 / ATLAS_ROWS as f32;
        let u0 = cell_col as f32 * inv_w;
        let v0 = cell_row as f32 * inv_h;
        (u0, v0, u0 + inv_w, v0 + inv_h)
    }
}

/// Sample a 5x7 glyph bitmap with crisp bilinear weighting into an 8x12 cell.
#[inline]
fn sample_5x7_to_8x12(rows: &[u8; 7], px: usize, py: usize) -> f32 {
    // Active glyph rectangle inside the 8x12 cell: x in [1, 7), y in [2, 10)
    // With crisp 1px horizontal scaling + slight vertical stretching for tall terminal clarity.
    if !(1..7).contains(&px) || !(2..10).contains(&py) {
        return 0.0;
    }
    let sx = (px - 1) as f32 * 5.0 / 6.0;
    let sy = (py - 2) as f32 * 7.0 / 8.0;

    let x0 = sx.floor() as usize;
    let y0 = sy.floor() as usize;
    let x1 = (x0 + 1).min(4);
    let y1 = (y0 + 1).min(6);
    let fx = sx - x0 as f32;
    let fy = sy - y0 as f32;

    let bit = |bx: usize, by: usize| -> f32 {
        if ((rows[by] >> (4 - bx)) & 1) != 0 {
            1.0
        } else {
            0.0
        }
    };

    let c00 = bit(x0, y0);
    let c10 = bit(x1, y0);
    let c01 = bit(x0, y1);
    let c11 = bit(x1, y1);

    let top = c00 + (c10 - c00) * fx;
    let bot = c01 + (c11 - c01) * fx;
    let v = top + (bot - top) * fy;
    // Slight contrast curve so thin strokes stay crisp and bright.
    if v >= 0.48 {
        (v * 1.15).min(1.0)
    } else if v >= 0.25 {
        v * 0.75
    } else {
        0.0
    }
}

/// Embedded crisp 5x7 monochrome bitmap font for printable ASCII `32..=126`.
/// Each row byte stores 5 pixels in bits `4..=0` (MSB left).
pub fn glyph_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        b'!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        b'"' => [0x0A, 0x0A, 0x0A, 0x00, 0x00, 0x00, 0x00],
        b'#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        b'$' => [0x04, 0x0F, 0x14, 0x0E, 0x05, 0x1E, 0x04],
        b'%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        b'&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        b'\'' => [0x06, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        b'(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        b')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        b'*' => [0x00, 0x04, 0x15, 0x0E, 0x15, 0x04, 0x00],
        b'+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        b',' => [0x00, 0x00, 0x00, 0x00, 0x06, 0x04, 0x08],
        b'-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x06],
        b'/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        b'0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        b'1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        b'3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        b'4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        b'5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        b'6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        b'7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        b'8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        b'9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        b':' => [0x00, 0x06, 0x06, 0x00, 0x06, 0x06, 0x00],
        b';' => [0x00, 0x06, 0x06, 0x00, 0x06, 0x04, 0x08],
        b'<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        b'=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        b'>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        b'?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        b'@' => [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0F],
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        b'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        b'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        b'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        b'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        b'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        b'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        b'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        b'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        b'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        b'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        b'[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        b'\\' => [0x10, 0x10, 0x08, 0x04, 0x02, 0x01, 0x01],
        b']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        b'^' => [0x04, 0x0A, 0x11, 0x00, 0x00, 0x00, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        b'`' => [0x08, 0x04, 0x02, 0x00, 0x00, 0x00, 0x00],
        b'a' => [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F],
        b'b' => [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x1E],
        b'c' => [0x00, 0x00, 0x0E, 0x10, 0x10, 0x11, 0x0E],
        b'd' => [0x01, 0x01, 0x0D, 0x13, 0x11, 0x11, 0x0F],
        b'e' => [0x00, 0x00, 0x0E, 0x11, 0x1F, 0x10, 0x0E],
        b'f' => [0x06, 0x09, 0x08, 0x1C, 0x08, 0x08, 0x08],
        b'g' => [0x00, 0x00, 0x0F, 0x11, 0x0F, 0x01, 0x0E],
        b'h' => [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x11],
        b'i' => [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E],
        b'j' => [0x02, 0x00, 0x06, 0x02, 0x02, 0x12, 0x0C],
        b'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12],
        b'l' => [0x0C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        b'm' => [0x00, 0x00, 0x1A, 0x15, 0x15, 0x11, 0x11],
        b'n' => [0x00, 0x00, 0x16, 0x19, 0x11, 0x11, 0x11],
        b'o' => [0x00, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        b'p' => [0x00, 0x00, 0x1E, 0x11, 0x1E, 0x10, 0x10],
        b'q' => [0x00, 0x00, 0x0D, 0x13, 0x0F, 0x01, 0x01],
        b'r' => [0x00, 0x00, 0x16, 0x19, 0x10, 0x10, 0x10],
        b's' => [0x00, 0x00, 0x0E, 0x10, 0x0E, 0x01, 0x1E],
        b't' => [0x08, 0x08, 0x1C, 0x08, 0x08, 0x09, 0x06],
        b'u' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x13, 0x0D],
        b'v' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x0A, 0x04],
        b'w' => [0x00, 0x00, 0x11, 0x11, 0x15, 0x15, 0x0A],
        b'x' => [0x00, 0x00, 0x11, 0x0A, 0x04, 0x0A, 0x11],
        b'y' => [0x00, 0x00, 0x11, 0x11, 0x0F, 0x01, 0x0E],
        b'z' => [0x00, 0x00, 0x1F, 0x02, 0x04, 0x08, 0x1F],
        b'{' => [0x02, 0x04, 0x04, 0x08, 0x04, 0x04, 0x02],
        b'|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'}' => [0x08, 0x04, 0x04, 0x02, 0x04, 0x04, 0x08],
        b'~' => [0x00, 0x00, 0x08, 0x15, 0x02, 0x00, 0x00],
        _ => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
    }
}

/// Width of a string rendered with `draw_big_text` (in character cells).
pub fn big_text_width(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut w = 0usize;
    for ch in text.chars() {
        let cw = match ch {
            ':' | '.' | '!' | ' ' => 2,
            _ => 4,
        };
        w += cw + 1;
    }
    w.saturating_sub(1)
}

/// Height of a string rendered with `draw_big_text` (in character cells).
pub const BIG_TEXT_HEIGHT: usize = 5;

/// Render chunky ASCII block-digit text (used by clocks, Pomodoro, countdowns, lettering).
pub fn draw_big_text(grid: &mut CellGrid, x: usize, y: usize, text: &str, fg: Rgb, ch_on: u8) {
    let mut cx = x;
    for ch in text.chars() {
        let rows = big_glyph_5row(ch.to_ascii_uppercase());
        let width = match ch {
            ':' | '.' | '!' | ' ' => 2,
            _ => 4,
        };
        for (ry, row) in rows.iter().enumerate() {
            for (rx, byte) in row.bytes().take(width).enumerate() {
                if byte != b' ' {
                    grid.set(cx + rx, y + ry, ch_on, fg);
                }
            }
        }
        cx += width + 1;
    }
}

fn big_glyph_5row(ch: char) -> [&'static str; 5] {
    match ch {
        '0' => ["####", "#  #", "#  #", "#  #", "####"],
        '1' => ["  # ", " ## ", "  # ", "  # ", " ###"],
        '2' => ["####", "   #", "####", "#   ", "####"],
        '3' => ["####", "   #", " ###", "   #", "####"],
        '4' => ["#  #", "#  #", "####", "   #", "   #"],
        '5' => ["####", "#   ", "####", "   #", "####"],
        '6' => ["####", "#   ", "####", "#  #", "####"],
        '7' => ["####", "   #", "  # ", " #  ", " #  "],
        '8' => ["####", "#  #", "####", "#  #", "####"],
        '9' => ["####", "#  #", "####", "   #", "####"],
        ':' => ["  ", "##", "  ", "##", "  "],
        '.' => ["  ", "  ", "  ", "  ", "##"],
        '-' => ["    ", "    ", "####", "    ", "    "],
        '/' => ["   #", "  # ", "  # ", " #  ", "#   "],
        '!' => ["# ", "# ", "# ", "  ", "# "],
        'A' => [" ## ", "#  #", "####", "#  #", "#  #"],
        'B' => ["### ", "#  #", "### ", "#  #", "### "],
        'C' => ["####", "#   ", "#   ", "#   ", "####"],
        'D' => ["### ", "#  #", "#  #", "#  #", "### "],
        'E' => ["####", "#   ", "### ", "#   ", "####"],
        'F' => ["####", "#   ", "### ", "#   ", "#   "],
        'G' => ["####", "#   ", "# ##", "#  #", "####"],
        'H' => ["#  #", "#  #", "####", "#  #", "#  #"],
        'I' => ["####", " ## ", " ## ", " ## ", "####"],
        'J' => ["   #", "   #", "   #", "#  #", " ## "],
        'K' => ["#  #", "# # ", "##  ", "# # ", "#  #"],
        'L' => ["#   ", "#   ", "#   ", "#   ", "####"],
        'M' => ["#  #", "####", "####", "#  #", "#  #"],
        'N' => ["#  #", "## #", "# ##", "#  #", "#  #"],
        'O' => [" ## ", "#  #", "#  #", "#  #", " ## "],
        'P' => ["### ", "#  #", "### ", "#   ", "#   "],
        'Q' => [" ## ", "#  #", "#  #", "# ##", " ###"],
        'R' => ["### ", "#  #", "### ", "# # ", "#  #"],
        'S' => [" ###", "#   ", " ## ", "   #", "### "],
        'T' => ["####", " ## ", " ## ", " ## ", " ## "],
        'U' => ["#  #", "#  #", "#  #", "#  #", " ## "],
        'V' => ["#  #", "#  #", "#  #", " ## ", " ## "],
        'W' => ["#  #", "#  #", "####", "####", "#  #"],
        'X' => ["#  #", " ## ", " ## ", " ## ", "#  #"],
        'Y' => ["#  #", "#  #", " ## ", " ## ", " ## "],
        'Z' => ["####", "  # ", " #  ", "#   ", "####"],
        _ => ["    ", "    ", "    ", "    ", "    "],
    }
}
