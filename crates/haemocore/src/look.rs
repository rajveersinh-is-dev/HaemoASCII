use crate::color::bayer_threshold;
use serde::{Deserialize, Serialize};

/// All 13 character looks matching AsciiLive's `AW.looks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CharLook {
    #[default]
    Ascii,
    Dicht,
    Zahlen,
    Binaer,
    Buchstaben,
    Bloecke,
    Punkte,
    Mosaik,
    Raster,
    Linien,
    Schraffur,
    Rauten,
    Kreuz,
}

impl CharLook {
    pub const ALL: &'static [CharLook] = &[
        Self::Ascii,
        Self::Dicht,
        Self::Zahlen,
        Self::Binaer,
        Self::Buchstaben,
        Self::Bloecke,
        Self::Punkte,
        Self::Mosaik,
        Self::Raster,
        Self::Linien,
        Self::Schraffur,
        Self::Rauten,
        Self::Kreuz,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Ascii => "ascii",
            Self::Dicht => "dicht",
            Self::Zahlen => "zahlen",
            Self::Binaer => "binaer",
            Self::Buchstaben => "buchstaben",
            Self::Bloecke => "bloecke",
            Self::Punkte => "punkte",
            Self::Mosaik => "mosaik",
            Self::Raster => "raster",
            Self::Linien => "linien",
            Self::Schraffur => "schraffur",
            Self::Rauten => "rauten",
            Self::Kreuz => "kreuz",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Ascii => "ASCII",
            Self::Dicht => "Dense",
            Self::Zahlen => "Numbers",
            Self::Binaer => "Binary",
            Self::Buchstaben => "Letters",
            Self::Bloecke => "Blocks",
            Self::Punkte => "Dots",
            Self::Mosaik => "Mosaic",
            Self::Raster => "Grid",
            Self::Linien => "Lines",
            Self::Schraffur => "Hatch",
            Self::Rauten => "Diamonds",
            Self::Kreuz => "Cross",
        }
    }

    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dicht" | "dense" => Self::Dicht,
            "zahlen" | "numbers" => Self::Zahlen,
            "binaer" | "binary" => Self::Binaer,
            "buchstaben" | "letters" => Self::Buchstaben,
            "bloecke" | "blocks" => Self::Bloecke,
            "punkte" | "dots" => Self::Punkte,
            "mosaik" | "mosaic" => Self::Mosaik,
            "raster" | "grid" => Self::Raster,
            "linien" | "lines" => Self::Linien,
            "schraffur" | "hatch" => Self::Schraffur,
            "rauten" | "diamonds" => Self::Rauten,
            "kreuz" | "cross" => Self::Kreuz,
            _ => Self::Ascii,
        }
    }

    /// Character density ramp from sparse (dark) to dense (bright).
    /// Uses clean ASCII + printable glyphs that render reliably in the built-in atlas.
    pub fn ramp(self) -> &'static [u8] {
        match self {
            Self::Ascii => b" .:-=+*#%@",
            Self::Dicht => {
                b" .'`^\",:;Il!i><~+_-?][}{1)(|/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$"
            }
            Self::Zahlen => b" 1742356980",
            Self::Binaer => b" 01",
            Self::Buchstaben => b" .acemnorsuvwxzABCDEFGHKMNOPQRWXYZ",
            Self::Bloecke => b" .:=#@", // mapped to block glyphs when atlas supports unicode
            Self::Punkte => b" .,:;oO@",
            Self::Mosaik => b" .-:=+*#%@",
            Self::Raster => b" -+|#",
            Self::Linien => b" _-=~#",
            Self::Schraffur => b" /\\X#",
            Self::Rauten => b" .<>^v*@",
            Self::Kreuz => b" .+xX*#",
        }
    }

    /// Map a brightness in `0.0..=1.0` to a glyph byte using 4×4 Bayer dithering.
    #[inline]
    pub fn map_brightness(self, brightness: f32, x: usize, y: usize) -> u8 {
        if brightness <= 0.02 {
            return b' ';
        }
        let ramp = self.ramp();
        let max_idx = ramp.len() - 1;
        let dither = bayer_threshold(x, y) / max_idx.max(1) as f32;
        let b = (brightness + dither).clamp(0.0, 1.0);
        let idx = (b * max_idx as f32).round() as usize;
        ramp[idx.min(max_idx)]
    }

    /// Optionally remap an existing character using look + brightness (when not `Ascii`).
    #[inline]
    pub fn remap_char(self, ch: u8, brightness: f32, x: usize, y: usize) -> u8 {
        if matches!(self, Self::Ascii) || ch == b' ' {
            return ch;
        }
        // Estimate ink weight of source glyph blended with color brightness.
        let ink = char_ink(ch);
        let combined = (ink * 0.55 + brightness * 0.45).clamp(0.0, 1.0);
        self.map_brightness(combined, x, y)
    }
}

/// Fast ink-density estimate for ASCII glyphs (0.0..=1.0).
#[inline]
pub fn char_ink(ch: u8) -> f32 {
    match ch {
        b' ' => 0.0,
        b'.' | b'`' | b'\'' => 0.12,
        b',' | b':' | b'-' | b'_' => 0.22,
        b';' | b'^' | b'~' | b'"' => 0.30,
        b'!' | b'i' | b'l' | b'|' | b'/' | b'\\' => 0.38,
        b'=' | b'+' | b'<' | b'>' | b'(' | b')' | b'[' | b']' | b'{' | b'}' => 0.48,
        b'*' | b'?' | b't' | b'r' | b'c' | b'x' | b'v' | b'z' | b'o' => 0.58,
        b'a'
        | b'e'
        | b'n'
        | b'u'
        | b's'
        | b'd'
        | b'b'
        | b'p'
        | b'q'
        | b'g'
        | b'0'..=b'7'
        | b'9' => 0.68,
        b'#' | b'%' | b'&' | b'$' | b'O' | b'Q' | b'X' | b'H' | b'K' | b'N' | b'R' => 0.80,
        b'@' | b'M' | b'W' | b'B' | b'8' => 0.94,
        _ => 0.52,
    }
}
