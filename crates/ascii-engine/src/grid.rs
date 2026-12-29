use haemocore::{CharLook, ColorTheme, Rgb};

/// Reusable character cell grid with zero per-frame allocation once sized.
#[derive(Debug, Clone)]
pub struct CellGrid {
    pub cols: usize,
    pub rows: usize,
    pub bg: Rgb,
    pub chars: Vec<u8>,
    pub fg: Vec<Rgb>,
    pub alpha: Vec<f32>,
}

impl CellGrid {
    pub fn new(cols: usize, rows: usize) -> Self {
        let len = cols.saturating_mul(rows);
        Self {
            cols,
            rows,
            bg: Rgb::BLACK,
            chars: vec![b' '; len],
            fg: vec![Rgb::WHITE; len],
            alpha: vec![0.0; len],
        }
    }

    /// Resize buffers only when dimensions actually change.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        if self.cols == cols && self.rows == rows {
            return;
        }
        self.cols = cols;
        self.rows = rows;
        let len = cols.saturating_mul(rows);
        self.chars.resize(len, b' ');
        self.fg.resize(len, Rgb::WHITE);
        self.alpha.resize(len, 0.0);
        self.clear(self.bg);
    }

    /// Clear every cell to space and reset background color without reallocating.
    pub fn clear(&mut self, bg: Rgb) {
        self.bg = bg;
        self.chars.fill(b' ');
        self.fg.fill(Rgb::WHITE);
        self.alpha.fill(0.0);
    }

    #[inline]
    pub fn index(&self, x: usize, y: usize) -> Option<usize> {
        if x < self.cols && y < self.rows {
            Some(y * self.cols + x)
        } else {
            None
        }
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, ch: u8, fg: Rgb) {
        if let Some(idx) = self.index(x, y) {
            self.chars[idx] = to_printable_ascii(ch);
            self.fg[idx] = fg;
            self.alpha[idx] = if ch == b' ' { 0.0 } else { 1.0 };
        }
    }

    #[inline]
    pub fn set_i(&mut self, x: isize, y: isize, ch: u8, fg: Rgb) {
        if x >= 0 && y >= 0 {
            self.set(x as usize, y as usize, ch, fg);
        }
    }

    /// Blend a character over the existing cell foreground/background.
    #[inline]
    pub fn blend_set(&mut self, x: usize, y: usize, ch: u8, fg: Rgb, a: f32) {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.001 || ch == b' ' {
            return;
        }
        if let Some(idx) = self.index(x, y) {
            let base = if self.alpha[idx] > 0.0 {
                self.fg[idx]
            } else {
                self.bg
            };
            self.chars[idx] = to_printable_ascii(ch);
            self.fg[idx] = fg.blend_over(base, a);
            self.alpha[idx] = self.alpha[idx].max(a);
        }
    }

    #[inline]
    pub fn blend_set_i(&mut self, x: isize, y: isize, ch: u8, fg: Rgb, a: f32) {
        if x >= 0 && y >= 0 {
            self.blend_set(x as usize, y as usize, ch, fg, a);
        }
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> Option<(u8, Rgb, f32)> {
        self.index(x, y)
            .map(|idx| (self.chars[idx], self.fg[idx], self.alpha[idx]))
    }

    /// Draw an ASCII string starting at `(x, y)` (clipping to bounds).
    pub fn put_str(&mut self, x: usize, y: usize, text: &str, fg: Rgb) {
        if y >= self.rows {
            return;
        }
        let mut cx = x;
        for ch in text.chars() {
            if cx >= self.cols {
                break;
            }
            let b = unicode_to_ascii(ch);
            if b != b' ' {
                self.set(cx, y, b, fg);
            }
            cx += 1;
        }
    }

    /// Draw an ASCII string overwriting spaces as well (opaque label background).
    pub fn put_str_opaque(&mut self, x: usize, y: usize, text: &str, fg: Rgb) {
        if y >= self.rows {
            return;
        }
        let mut cx = x;
        for ch in text.chars() {
            if cx >= self.cols {
                break;
            }
            self.set(cx, y, unicode_to_ascii(ch), fg);
            cx += 1;
        }
    }

    /// Draw a string horizontally centered on row `y`.
    pub fn put_centered(&mut self, y: usize, text: &str, fg: Rgb) {
        let len = text.chars().count();
        let x = self.cols.saturating_sub(len) / 2;
        self.put_str(x, y, text, fg);
    }

    /// Fill a rectangle with a character and color.
    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, ch: u8, fg: Rgb) {
        let x_end = x.saturating_add(w).min(self.cols);
        let y_end = y.saturating_add(h).min(self.rows);
        for yy in y..y_end {
            let row_start = yy * self.cols;
            for xx in x..x_end {
                let idx = row_start + xx;
                self.chars[idx] = to_printable_ascii(ch);
                self.fg[idx] = fg;
                self.alpha[idx] = if ch == b' ' { 0.0 } else { 1.0 };
            }
        }
    }

    /// Clear the interior of a rectangle back to spaces with optional panel fill.
    pub fn clear_rect(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        fill_char: u8,
        fill_fg: Rgb,
    ) {
        let x_end = x.saturating_add(w).min(self.cols);
        let y_end = y.saturating_add(h).min(self.rows);
        for yy in y..y_end {
            let row_start = yy * self.cols;
            for xx in x..x_end {
                let idx = row_start + xx;
                self.chars[idx] = fill_char;
                self.fg[idx] = fill_fg;
                self.alpha[idx] = if fill_char == b' ' { 0.0 } else { 0.25 };
            }
        }
    }

    /// Draw a box border using AsciiLive frame styles:
    /// `none`, `panel`, `line`, `round`, `double`, `ascii`.
    pub fn draw_box(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        style: &str,
        fg: Rgb,
        fill_bg: Option<Rgb>,
    ) {
        if w < 2 || h < 2 {
            return;
        }
        let s = style.trim().to_ascii_lowercase();
        if let Some(bg_fill) = fill_bg {
            if s == "panel" {
                self.clear_rect(x, y, w, h, b' ', bg_fill);
            } else {
                self.clear_rect(x + 1, y + 1, w - 2, h - 2, b' ', bg_fill);
            }
        }
        if s == "none" {
            return;
        }
        let (tl, tr, bl, br, hz, vt) = match s.as_str() {
            "panel" => (b'.', b'.', b'\'', b'\'', b'-', b'|'),
            "round" => (b'/', b'\\', b'\\', b'/', b'-', b'|'),
            "double" => (b'#', b'#', b'#', b'#', b'=', b'|'),
            "line" => (b'+', b'+', b'+', b'+', b'-', b'|'),
            _ => (b'+', b'+', b'+', b'+', b'-', b'|'), // ascii
        };

        let x1 = x.saturating_add(w - 1);
        let y1 = y.saturating_add(h - 1);

        if s == "panel" {
            // Subtle top & bottom framing line for panel style
            for xx in x + 1..x1 {
                self.set(xx, y, b'_', fg.shade(0.55));
                self.set(xx, y1, b'-', fg.shade(0.45));
            }
            return;
        }

        self.set(x, y, tl, fg);
        self.set(x1, y, tr, fg);
        self.set(x, y1, bl, fg);
        self.set(x1, y1, br, fg);
        for xx in (x + 1)..x1 {
            self.set(xx, y, hz, fg);
            self.set(xx, y1, hz, fg);
        }
        for yy in (y + 1)..y1 {
            self.set(x, yy, vt, fg);
            self.set(x1, yy, vt, fg);
        }
    }

    /// Bresenham integer line drawing between `(x0, y0)` and `(x1, y1)`.
    pub fn draw_line(&mut self, x0: isize, y0: isize, x1: isize, y1: isize, ch: u8, fg: Rgb) {
        let mut cx = x0;
        let mut cy = y0;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let max_steps = (self.cols + self.rows) * 4;
        for _ in 0..max_steps {
            self.set_i(cx, cy, ch, fg);
            if cx == x1 && cy == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                cx += sx;
            }
            if e2 <= dx {
                err += dx;
                cy += sy;
            }
        }
    }

    /// Remap all cells in-place using the selected `CharLook` and `ColorTheme`.
    pub fn apply_look_and_theme(&mut self, look: CharLook, theme: &ColorTheme) {
        let tint = theme.tint_rgb();
        let remap_chars = !matches!(look, CharLook::Ascii);
        if !remap_chars && tint.is_none() {
            return;
        }
        if let Some(t) = tint {
            self.bg = self.bg.remap_tint(t).shade(0.6);
        }
        let cols = self.cols.max(1);
        for (idx, ch) in self.chars.iter_mut().enumerate() {
            if *ch == b' ' {
                continue;
            }
            let mut color = self.fg[idx];
            let lum = color.luminance();
            if let Some(t) = tint {
                color = color.remap_tint(t);
                self.fg[idx] = color;
            }
            if remap_chars {
                let x = idx % cols;
                let y = idx / cols;
                *ch = look.remap_char(*ch, lum, x, y);
            }
        }
    }

    /// Count non-space cells (useful for tests & diagnostics).
    pub fn non_empty_count(&self) -> usize {
        self.chars.iter().filter(|&&c| c != b' ').count()
    }
}

#[inline]
fn to_printable_ascii(ch: u8) -> u8 {
    if (32..=126).contains(&ch) {
        ch
    } else {
        b' '
    }
}

/// Fold common Unicode glyphs to clean printable ASCII equivalents.
#[inline]
pub fn unicode_to_ascii(ch: char) -> u8 {
    if ch.is_ascii() {
        let b = ch as u8;
        return if (32..=126).contains(&b) { b } else { b' ' };
    }
    match ch {
        'ä' => b'a',
        'ö' => b'o',
        'ü' => b'u',
        'Ä' => b'A',
        'Ö' => b'O',
        'Ü' => b'U',
        'ß' => b's',
        'é' | 'è' | 'ê' | 'ë' => b'e',
        'á' | 'à' | 'â' | 'ã' => b'a',
        'í' | 'ì' | 'î' => b'i',
        'ó' | 'ò' | 'ô' | 'õ' => b'o',
        'ú' | 'ù' | 'û' => b'u',
        '–' | '—' | '─' | '═' => b'-',
        '│' | '║' => b'|',
        '┌' | '┐' | '└' | '┘' | '╭' | '╮' | '╰' | '╯' | '╔' | '╗' | '╚' | '╝' | '┼' => {
            b'+'
        }
        '█' | '▓' => b'#',
        '▒' | '░' => b':',
        '·' | '•' => b'.',
        '°' => b'o',
        '→' | '▸' => b'>',
        '←' | '◂' => b'<',
        '↑' => b'^',
        '↓' => b'v',
        '×' => b'x',
        '✓' | '✔' => b'x',
        _ => b'?',
    }
}
