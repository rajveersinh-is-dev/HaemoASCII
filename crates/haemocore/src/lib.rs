pub mod color;
pub mod i18n;
pub mod layout;
pub mod look;
pub mod rng;
pub mod theme;

pub use color::{bayer_threshold, gradient, Rgb, BAYER_4X4};
pub use i18n::{tr, Lang, UiKey};
pub use layout::{
    BgSpec, LayoutDoc, LayoutEnvelope, LayoutSettings, TileSpec, TileType, MAX_LAYOUT_BYTES,
};
pub use look::{char_ink, CharLook};
pub use rng::{fbm2, hash2, value_noise2, Rng};
pub use theme::{ColorTheme, PostEffects};

/// Pointer state forwarded from the desktop tracker or preview widget.
#[derive(Debug, Clone, Copy, Default)]
pub struct MouseState {
    /// Normalized cursor X in `0.0..=1.0`.
    pub x: f32,
    /// Normalized cursor Y in `0.0..=1.0`.
    pub y: f32,
    pub inside: bool,
    pub down: bool,
    pub click_pulse: f32,
}

/// Live system resource snapshot fed into `system` tiles and performance UI.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemSnapshot {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_pct: f32,
    pub battery_pct: f32,
    pub charging: bool,
    pub on_battery: bool,
}

/// Now-playing media snapshot fed into `nowplaying` tiles.
#[derive(Debug, Clone, Default)]
pub struct MediaSnapshot {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position_sec: f32,
    pub duration_sec: f32,
}

/// Pomodoro state snapshot fed into `pomodoro` tiles.
#[derive(Debug, Clone, Copy, Default)]
pub struct PomodoroSnapshot {
    pub running: bool,
    pub elapsed_sec: f32,
}

/// Cached weather snapshot (Open-Meteo or offline default).
#[derive(Debug, Clone)]
pub struct WeatherSnapshot {
    pub location: String,
    pub temp_c: f32,
    pub condition: String,
    pub forecast_high_c: [f32; 3],
    pub forecast_low_c: [f32; 3],
}

impl Default for WeatherSnapshot {
    fn default() -> Self {
        Self {
            location: "Offline".into(),
            temp_c: 18.0,
            condition: "Clear".into(),
            forecast_high_c: [20.0, 19.0, 21.0],
            forecast_low_c: [12.0, 11.0, 13.0],
        }
    }
}

/// Combined live data passed to wallpapers and tile layouts each frame.
#[derive(Debug, Clone)]
pub struct LiveData {
    pub system: SystemSnapshot,
    pub media: MediaSnapshot,
    pub pomodoro: PomodoroSnapshot,
    pub weather: WeatherSnapshot,
    pub audio_bands: [f32; 48],
    pub has_audio: bool,
}

impl Default for LiveData {
    fn default() -> Self {
        Self {
            system: SystemSnapshot::default(),
            media: MediaSnapshot::default(),
            pomodoro: PomodoroSnapshot::default(),
            weather: WeatherSnapshot::default(),
            audio_bands: [0.0; 48],
            has_audio: false,
        }
    }
}

/// Active desktop pet species.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PetKind {
    #[default]
    None,
    Cat,
    Goldfish,
}

impl PetKind {
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cat" | "katze" => Self::Cat,
            "fish" | "goldfish" | "fisch" => Self::Goldfish,
            _ => Self::None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Cat => "cat",
            Self::Goldfish => "goldfish",
        }
    }
}

/// Generate a crisp square RGBA brand icon for HaemoASCII (obsidian rounded square,
/// glowing `#ff5c5c` coral border, and stylized terminal `H//` glyph).
/// Used by both the window/taskbar icon and the Win32 system tray icon.
pub fn app_icon_rgba(size: u32) -> Vec<u8> {
    let s = size.max(16) as usize;
    let mut out = vec![0u8; s * s * 4];
    let sf = s as f32;
    let radius = sf * 0.22;

    // 7x7 stylized "H" + accent terminal bar in center
    const GLYPH: [&[u8]; 7] = [
        b"#...#.#", b"#...#..", b"#...#.#", b"#####..", b"#...#.#", b"#...#..", b"#...#.#",
    ];

    for y in 0..s {
        for x in 0..s {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            // Signed distance to rounded square inset by 0.5px
            let half = sf * 0.5 - 0.5;
            let dx = (fx - sf * 0.5).abs() - (half - radius);
            let dy = (fy - sf * 0.5).abs() - (half - radius);
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let inside = dx.max(dy).min(0.0);
            let sdf = outside + inside - radius;

            let alpha = (0.5 - sdf).clamp(0.0, 1.0);
            if alpha <= 0.001 {
                continue;
            }

            // Deep obsidian radial background
            let nx = (fx / sf) - 0.5;
            let ny = (fy / sf) - 0.5;
            let d = (nx * nx + ny * ny).sqrt();
            let mut r = (24.0 - d * 18.0).clamp(11.0, 28.0);
            let mut g = (27.0 - d * 20.0).clamp(12.0, 32.0);
            let mut b = (39.0 - d * 24.0).clamp(18.0, 46.0);

            // Subtle coral-red glowing inner border
            if sdf > -sf * 0.095 && sdf <= 0.0 {
                let edge_t = ((sdf + sf * 0.095) / (sf * 0.095)).clamp(0.0, 1.0);
                let border_mix = if sdf > -sf * 0.06 {
                    0.92
                } else {
                    edge_t * 0.28
                };
                r = r * (1.0 - border_mix) + 255.0 * border_mix;
                g = g * (1.0 - border_mix) + 92.0 * border_mix;
                b = b * (1.0 - border_mix) + 92.0 * border_mix;
            }

            // Stylized ASCII "H:" emblem centered inside the badge
            let pad = sf * 0.22;
            let gw = sf - pad * 2.0;
            let ux = (fx - pad) / gw;
            let uy = (fy - pad) / gw;
            if (0.0..1.0).contains(&ux) && (0.0..1.0).contains(&uy) {
                let gx = ((ux * 7.0).floor() as usize).min(6);
                let gy = ((uy * 7.0).floor() as usize).min(6);
                let cell_x = (ux * 7.0).fract();
                let cell_y = (uy * 7.0).fract();
                let in_cell = cell_x > 0.12 && cell_x < 0.88 && cell_y > 0.12 && cell_y < 0.88;
                if GLYPH[gy][gx] == b'#' && in_cell {
                    if gx <= 4 {
                        // Crisp bright coral-white "H"
                        r = 255.0;
                        g = 110.0 + (1.0 - uy) * 95.0;
                        b = 110.0 + (1.0 - uy) * 95.0;
                    } else {
                        // Mint-cyan cursor/dot column
                        r = 95.0;
                        g = 238.0;
                        b = 185.0;
                    }
                }
            }

            let off = (y * s + x) * 4;
            out[off] = r.clamp(0.0, 255.0) as u8;
            out[off + 1] = g.clamp(0.0, 255.0) as u8;
            out[off + 2] = b.clamp(0.0, 255.0) as u8;
            out[off + 3] = (alpha * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip_and_remap() {
        let c = Rgb::from_hex("#ffb020").unwrap();
        assert_eq!(c.to_hex(), "#ffb020");
        assert!(c.luminance() > 0.5);
        let mapped = c.remap_tint(Rgb::from_hex("#37ff6b").unwrap());
        assert!(mapped.g > mapped.r);
    }

    #[test]
    fn layout_export_strips_personal_fields() {
        let mut doc = LayoutDoc::default_layout();
        doc.tiles
            .push(TileSpec::new("n1", TileType::Notes, 0.2, 0.2));
        let mut w = TileSpec::new("w1", TileType::Weather, 0.8, 0.2);
        w.extra.insert("place".into(), "Berlin".into());
        w.extra.insert("autoPlace".into(), true.into());
        doc.tiles.push(w);

        let env = LayoutEnvelope::from_layout("Test", &doc);
        let json = env.to_json_pretty().unwrap();
        let parsed = LayoutEnvelope::parse_json(&json).unwrap();
        assert!(!parsed.layout.tiles[3].extra.contains_key("items"));
        assert!(!parsed.layout.tiles[4].extra.contains_key("place"));
        assert!(!parsed.layout.tiles[4].extra.contains_key("autoPlace"));
    }

    #[test]
    fn all_thirteen_looks_and_languages_present() {
        assert_eq!(CharLook::ALL.len(), 13);
        assert_eq!(Lang::ALL.len(), 13);
        assert_eq!(TileType::ALL.len(), 13);
    }
}
