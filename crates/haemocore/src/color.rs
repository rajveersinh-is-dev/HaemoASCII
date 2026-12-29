use serde::{Deserialize, Serialize};

/// 8-bit RGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    #[inline]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parse `#rrggbb`, `#rgb`, or `rrggbb` into `Rgb`.
    pub fn from_hex(s: &str) -> Option<Self> {
        let hex = s.trim().trim_start_matches('#');
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self { r, g, b })
            }
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(Self { r, g, b })
            }
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    #[inline]
    pub fn to_u32_rgba(self, alpha: u8) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16) | ((alpha as u32) << 24)
    }

    #[inline]
    pub fn to_f32_array(self) -> [f32; 3] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
        ]
    }

    /// Perceived relative luminance (Rec. 709) in 0.0..=1.0.
    #[inline]
    pub fn luminance(self) -> f32 {
        (0.2126 * self.r as f32 + 0.7152 * self.g as f32 + 0.0722 * self.b as f32) / 255.0
    }

    /// Linearly interpolate between two colors.
    #[inline]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self {
            r: (self.r as f32 * inv + other.r as f32 * t).round() as u8,
            g: (self.g as f32 * inv + other.g as f32 * t).round() as u8,
            b: (self.b as f32 * inv + other.b as f32 * t).round() as u8,
        }
    }

    /// Multiply brightness by `factor` (0.0..=2.0).
    #[inline]
    pub fn shade(self, factor: f32) -> Self {
        Self {
            r: (self.r as f32 * factor).clamp(0.0, 255.0).round() as u8,
            g: (self.g as f32 * factor).clamp(0.0, 255.0).round() as u8,
            b: (self.b as f32 * factor).clamp(0.0, 255.0).round() as u8,
        }
    }

    /// Blend `self` over `bg` with alpha `a` in 0.0..=1.0.
    #[inline]
    pub fn blend_over(self, bg: Self, a: f32) -> Self {
        bg.lerp(self, a)
    }

    /// Remap a color to a monochrome theme tint preserving perceived luminance.
    #[inline]
    pub fn remap_tint(self, tint: Self) -> Self {
        let lum = self.luminance();
        let lifted = lum.powf(0.88);
        let boost = if lum > 0.78 {
            (lum - 0.78) / 0.22 * 0.45
        } else {
            0.0
        };
        let base = tint.shade(lifted * 1.15);
        base.lerp(Self::WHITE, boost)
    }
}

/// Sample a multi-stop gradient at `t` in 0.0..=1.0.
pub fn gradient(stops: &[Rgb], t: f32) -> Rgb {
    if stops.is_empty() {
        return Rgb::WHITE;
    }
    if stops.len() == 1 {
        return stops[0];
    }
    let t = t.clamp(0.0, 1.0);
    let scaled = t * (stops.len() - 1) as f32;
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    let local_t = scaled - idx as f32;
    stops[idx].lerp(stops[idx + 1], local_t)
}

/// Normalized 4×4 Bayer dithering matrix centered around 0.0 (-0.5..=0.5).
pub const BAYER_4X4: [[f32; 4]; 4] = [
    [
        0.0 / 16.0 - 0.5,
        8.0 / 16.0 - 0.5,
        2.0 / 16.0 - 0.5,
        10.0 / 16.0 - 0.5,
    ],
    [
        12.0 / 16.0 - 0.5,
        4.0 / 16.0 - 0.5,
        14.0 / 16.0 - 0.5,
        6.0 / 16.0 - 0.5,
    ],
    [
        3.0 / 16.0 - 0.5,
        11.0 / 16.0 - 0.5,
        1.0 / 16.0 - 0.5,
        9.0 / 16.0 - 0.5,
    ],
    [
        15.0 / 16.0 - 0.5,
        7.0 / 16.0 - 0.5,
        13.0 / 16.0 - 0.5,
        5.0 / 16.0 - 0.5,
    ],
];

#[inline]
pub fn bayer_threshold(x: usize, y: usize) -> f32 {
    BAYER_4X4[y & 3][x & 3]
}
