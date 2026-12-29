use crate::color::Rgb;
use serde::{Deserialize, Serialize};

/// Named color themes matching AsciiLive's `AW.themes`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ColorTheme {
    #[default]
    Original,
    Amber,
    Green,
    Ice,
    Rose,
    Violet,
    Mono,
    Custom(String),
}

impl ColorTheme {
    pub const PRESETS: &'static [(&'static str, &'static str, &'static str)] = &[
        ("", "Original", "#6cc8ff"),
        ("amber", "Amber", "#ffb020"),
        ("green", "Matrix Green", "#37ff6b"),
        ("ice", "Ice Blue", "#6cc8ff"),
        ("rose", "Rosé", "#ff6fa8"),
        ("violet", "Violet", "#a988ff"),
        ("mono", "Black & White", "#dcdce2"),
    ];

    pub fn from_str_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "original" => Self::Original,
            "amber" => Self::Amber,
            "green" => Self::Green,
            "ice" => Self::Ice,
            "rose" => Self::Rose,
            "violet" => Self::Violet,
            "mono" => Self::Mono,
            other => {
                if Rgb::from_hex(other).is_some() {
                    Self::Custom(other.to_string())
                } else {
                    Self::Original
                }
            }
        }
    }

    pub fn id(&self) -> String {
        match self {
            Self::Original => String::new(),
            Self::Amber => "amber".into(),
            Self::Green => "green".into(),
            Self::Ice => "ice".into(),
            Self::Rose => "rose".into(),
            Self::Violet => "violet".into(),
            Self::Mono => "mono".into(),
            Self::Custom(hex) => hex.clone(),
        }
    }

    /// Tint color used for brightness-preserving remapping, or `None` for Original.
    pub fn tint_rgb(&self) -> Option<Rgb> {
        match self {
            Self::Original => None,
            Self::Amber => Rgb::from_hex("#ffb020"),
            Self::Green => Rgb::from_hex("#37ff6b"),
            Self::Ice => Rgb::from_hex("#6cc8ff"),
            Self::Rose => Rgb::from_hex("#ff6fa8"),
            Self::Violet => Rgb::from_hex("#a988ff"),
            Self::Mono => Rgb::from_hex("#dcdce2"),
            Self::Custom(hex) => Rgb::from_hex(hex),
        }
    }
}

/// All 6 post-processing effects matching AsciiLive's `AW.effects` (0.0..=1.0).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PostEffects {
    #[serde(default)]
    pub scan: f32,
    #[serde(default)]
    pub curve: f32,
    #[serde(default)]
    pub chroma: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub grain: f32,
    #[serde(default)]
    pub glitch: f32,
    #[serde(default = "default_glow")]
    pub glow: f32,
}

fn default_glow() -> f32 {
    0.45
}

impl Default for PostEffects {
    fn default() -> Self {
        Self {
            scan: 0.0,
            curve: 0.0,
            chroma: 0.0,
            vignette: 0.0,
            grain: 0.0,
            glitch: 0.0,
            glow: default_glow(),
        }
    }
}

impl PostEffects {
    pub fn clamped(self) -> Self {
        Self {
            scan: self.scan.clamp(0.0, 1.0),
            curve: self.curve.clamp(0.0, 1.0),
            chroma: self.chroma.clamp(0.0, 1.0),
            vignette: self.vignette.clamp(0.0, 1.0),
            grain: self.grain.clamp(0.0, 1.0),
            glitch: self.glitch.clamp(0.0, 1.0),
            glow: self.glow.clamp(0.0, 1.0),
        }
    }
}
