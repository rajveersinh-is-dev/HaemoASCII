use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum `.asciilive` layout file size (500 KB, matching AsciiLive).
pub const MAX_LAYOUT_BYTES: usize = 500 * 1024;

/// Top-level `.asciilive` shareable layout envelope (`format: "asciilive-layout"`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutEnvelope {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: BTreeMap<String, String>,
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub settings: LayoutSettings,
    pub layout: LayoutDoc,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LayoutSettings {
    #[serde(rename = "fontSize", default)]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub glow: Option<f32>,
    #[serde(default)]
    pub theme: Option<String>,
}

/// Core layout document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutDoc {
    #[serde(default = "default_v")]
    pub v: u32,
    #[serde(default)]
    pub bg: BgSpec,
    #[serde(default)]
    pub tiles: Vec<TileSpec>,
}

fn default_v() -> u32 {
    1
}

/// Background style specification for tile layouts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BgSpec {
    #[serde(default = "default_bg_style")]
    pub style: String, // sterne | verlauf | punkte | regen | wellen | matrix | leer
    #[serde(default = "default_bg_c1")]
    pub color1: String,
    #[serde(default = "default_bg_c2")]
    pub color2: String,
    #[serde(default = "default_dim")]
    pub dim: f32,
    #[serde(default = "default_charset")]
    pub charset: String, // ascii | unicode
}

fn default_bg_style() -> String {
    "sterne".into()
}
fn default_bg_c1() -> String {
    "#060912".into()
}
fn default_bg_c2() -> String {
    "#193055".into()
}
fn default_dim() -> f32 {
    0.55
}
fn default_charset() -> String {
    "ascii".into()
}

impl Default for BgSpec {
    fn default() -> Self {
        Self {
            style: default_bg_style(),
            color1: default_bg_c1(),
            color2: default_bg_c2(),
            dim: default_dim(),
            charset: default_charset(),
        }
    }
}

/// All 13 tile types matching `wallpapers/kacheln/tiles.js`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TileType {
    Clock,
    Date,
    Text,
    Calendar,
    Weather,
    Countdown,
    Progress,
    System,
    Notes,
    Pomodoro,
    Worldclock,
    Nowplaying,
    Spectrum,
}

impl TileType {
    pub const ALL: &'static [TileType] = &[
        Self::Clock,
        Self::Date,
        Self::Text,
        Self::Calendar,
        Self::Weather,
        Self::Countdown,
        Self::Progress,
        Self::System,
        Self::Notes,
        Self::Pomodoro,
        Self::Worldclock,
        Self::Nowplaying,
        Self::Spectrum,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Clock => "Clock",
            Self::Date => "Date",
            Self::Text => "Text",
            Self::Calendar => "Calendar",
            Self::Weather => "Weather",
            Self::Countdown => "Countdown",
            Self::Progress => "Progress",
            Self::System => "System",
            Self::Notes => "Notes",
            Self::Pomodoro => "Pomodoro",
            Self::Worldclock => "World Clock",
            Self::Nowplaying => "Now Playing",
            Self::Spectrum => "Spectrum",
        }
    }
}

/// Single tile instance inside a `LayoutDoc`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileSpec {
    pub id: String,
    #[serde(rename = "type")]
    pub tile_type: TileType,
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_size")]
    pub size: f32,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default = "default_frame")]
    pub frame: String, // none | panel | line | round | double | ascii
    #[serde(rename = "textStyle", default = "default_text_style")]
    pub text_style: String, // normal | spaced | upper | big | bigbold | bigserif
    #[serde(default = "default_align")]
    pub align: String, // left | center | right
    // Tile-specific fields preserved losslessly
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn default_size() -> f32 {
    1.0
}
fn default_color() -> String {
    "#d8ecff".into()
}
fn default_accent() -> String {
    "#5ec2ff".into()
}
fn default_frame() -> String {
    "round".into()
}
fn default_text_style() -> String {
    "normal".into()
}
fn default_align() -> String {
    "center".into()
}

impl TileSpec {
    pub fn new(id: impl Into<String>, tile_type: TileType, x: f32, y: f32) -> Self {
        let mut extra = BTreeMap::new();
        match tile_type {
            TileType::Clock => {
                extra.insert("style".into(), "block".into());
                extra.insert("seconds".into(), true.into());
                extra.insert("h24".into(), true.into());
            }
            TileType::Date => {
                extra.insert("format".into(), "weekdayDate".into());
            }
            TileType::Text => {
                extra.insert("text".into(), "HaemoASCII|Native Rust".into());
            }
            TileType::Calendar => {
                extra.insert("weekStart".into(), "mo".into());
            }
            TileType::Weather => {
                extra.insert("unit".into(), "c".into());
                extra.insert("forecast".into(), true.into());
            }
            TileType::Countdown => {
                extra.insert("label".into(), "New Year".into());
                extra.insert("target".into(), "2027-01-01".into());
                extra.insert("mode".into(), "detail".into());
            }
            TileType::Progress => {
                extra.insert("style".into(), "blocks".into());
                extra.insert("show".into(), "day,year".into());
            }
            TileType::Notes => {
                extra.insert("title".into(), "Tasks".into());
                extra.insert(
                    "items".into(),
                    "[x] Build renderer|[ ] Enjoy wallpaper".into(),
                );
                extra.insert("width".into(), 28.into());
            }
            TileType::Pomodoro => {
                extra.insert("work".into(), 25.into());
                extra.insert("short".into(), 5.into());
                extra.insert("long".into(), 15.into());
                extra.insert("rounds".into(), 4.into());
            }
            TileType::Worldclock => {
                extra.insert("cities".into(), "Tokyo|London|New York".into());
                extra.insert("layout".into(), "list".into());
            }
            TileType::Nowplaying => {
                extra.insert("width".into(), 32.into());
            }
            TileType::Spectrum => {
                extra.insert("style".into(), "bars".into());
                extra.insert("bars".into(), 24.into());
                extra.insert("height".into(), 6.into());
            }
            TileType::System => {}
        }
        Self {
            id: id.into(),
            tile_type,
            x,
            y,
            size: 1.0,
            color: default_color(),
            accent: default_accent(),
            frame: default_frame(),
            text_style: default_text_style(),
            align: default_align(),
            extra,
        }
    }

    pub fn get_str<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.extra
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or(fallback)
    }

    pub fn get_bool(&self, key: &str, fallback: bool) -> bool {
        self.extra
            .get(key)
            .and_then(|v| v.as_bool())
            .unwrap_or(fallback)
    }

    pub fn get_i64(&self, key: &str, fallback: i64) -> i64 {
        self.extra
            .get(key)
            .and_then(|v| v.as_i64())
            .unwrap_or(fallback)
    }
}

impl LayoutDoc {
    pub fn default_layout() -> Self {
        let mut clock = TileSpec::new("t_clock", TileType::Clock, 0.5, 0.34);
        clock.frame = "none".into();
        let mut date = TileSpec::new("t_date", TileType::Date, 0.5, 0.54);
        date.frame = "none".into();
        let mut prog = TileSpec::new("t_prog", TileType::Progress, 0.5, 0.66);
        prog.frame = "ascii".into();
        Self {
            v: 1,
            bg: BgSpec::default(),
            tiles: vec![clock, date, prog],
        }
    }

    /// Built-in starter templates matching AsciiLive's community layouts.
    pub fn templates() -> Vec<(&'static str, Self)> {
        let mut amber = Self::default_layout();
        amber.bg = BgSpec {
            style: "matrix".into(),
            color1: "#1a0f00".into(),
            color2: "#5a3a08".into(),
            dim: 0.35,
            charset: "ascii".into(),
        };
        for t in &mut amber.tiles {
            t.color = "#ffb020".into();
            t.accent = "#ffd37a".into();
        }

        let mut focus = Self {
            v: 1,
            bg: BgSpec {
                style: "punkte".into(),
                color1: "#090c14".into(),
                color2: "#26324d".into(),
                dim: 0.4,
                charset: "ascii".into(),
            },
            tiles: vec![
                TileSpec::new("t_pomo", TileType::Pomodoro, 0.5, 0.35),
                TileSpec::new("t_notes", TileType::Notes, 0.24, 0.65),
                TileSpec::new("t_sys", TileType::System, 0.76, 0.65),
            ],
        };
        focus.tiles[0].frame = "double".into();

        let music = Self {
            v: 1,
            bg: BgSpec {
                style: "wellen".into(),
                color1: "#0a0618".into(),
                color2: "#3b1c68".into(),
                dim: 0.5,
                charset: "ascii".into(),
            },
            tiles: vec![
                TileSpec::new("t_np", TileType::Nowplaying, 0.5, 0.36),
                TileSpec::new("t_spec", TileType::Spectrum, 0.5, 0.64),
            ],
        };

        let world = Self {
            v: 1,
            bg: BgSpec {
                style: "sterne".into(),
                color1: "#040b14".into(),
                color2: "#163554".into(),
                dim: 0.55,
                charset: "ascii".into(),
            },
            tiles: vec![
                TileSpec::new("t_clock", TileType::Clock, 0.5, 0.28),
                TileSpec::new("t_wc", TileType::Worldclock, 0.28, 0.62),
                TileSpec::new("t_cal", TileType::Calendar, 0.72, 0.62),
            ],
        };

        vec![
            ("Minimal Clock", Self::default_layout()),
            ("Amber Terminal", amber),
            ("Focus Desk", focus),
            ("Music Corner", music),
            ("World Traveller", world),
        ]
    }

    /// Return a sanitized copy safe for `.asciilive` export:
    /// strips `notes.items`, `weather.place`, and `weather.autoPlace`.
    pub fn sanitized_for_export(&self) -> Self {
        let mut copy = self.clone();
        for tile in &mut copy.tiles {
            match tile.tile_type {
                TileType::Notes => {
                    tile.extra.remove("items");
                }
                TileType::Weather => {
                    tile.extra.remove("place");
                    tile.extra.remove("autoPlace");
                }
                _ => {}
            }
        }
        copy
    }
}

impl LayoutEnvelope {
    pub fn from_layout(name: impl Into<String>, layout: &LayoutDoc) -> Self {
        Self {
            format: "asciilive-layout".into(),
            version: 1,
            name: name.into(),
            author: "HaemoASCII User".into(),
            description: BTreeMap::new(),
            app: env!("CARGO_PKG_VERSION").into(),
            settings: LayoutSettings::default(),
            layout: layout.sanitized_for_export(),
        }
    }

    pub fn parse_json(json: &str) -> Result<Self, String> {
        if json.len() > MAX_LAYOUT_BYTES {
            return Err("Layout file exceeds 500 KB limit".into());
        }
        let env: Self =
            serde_json::from_str(json).map_err(|e| format!("Invalid layout JSON: {e}"))?;
        if env.format != "asciilive-layout" {
            return Err(format!("Unsupported layout format: {}", env.format));
        }
        Ok(env)
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Serialize error: {e}"))
    }
}
