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
