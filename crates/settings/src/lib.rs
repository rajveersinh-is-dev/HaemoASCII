use chrono::{DateTime, Local, NaiveTime, Timelike};
use haemocore::{CharLook, ColorTheme, LayoutDoc, PetKind, PostEffects};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};

mod pet_serde {
    use super::*;

    pub fn serialize<S: Serializer>(pet: &PetKind, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(pet.id())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PetKind, D::Error> {
        let raw = String::deserialize(d)?;
        Ok(PetKind::from_id(&raw))
    }
}

/// Supported frame-rate profiles mapped to target FPS.
pub fn fps_for_profile(profile: &str) -> u32 {
    match profile.trim().to_ascii_lowercase().as_str() {
        "eco" | "battery" | "15" => 15,
        "balanced" | "default" | "24" => 24,
        "smooth" | "30" => 30,
        "high" | "ultra" | "60" => 60,
        _ => 24,
    }
}

/// Returns the canonical profile id for a given FPS value.
pub fn profile_for_fps(fps: u32) -> &'static str {
    match fps {
        0..=18 => "eco",
        19..=27 => "balanced",
        28..=45 => "smooth",
        _ => "high",
    }
}

/// Playlist rotation settings (mutually exclusive with Day/Night scheduling).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistSettings {
    pub enabled: bool,
    pub items: Vec<String>,
    pub interval_minutes: u32,
    pub shuffle: bool,
    pub current_index: usize,
    /// Unix timestamp (seconds) of the last rotation advance.
    pub last_switch_unix: i64,
}

impl Default for PlaylistSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            items: Vec::new(),
            interval_minutes: 30,
            shuffle: false,
            current_index: 0,
            last_switch_unix: 0,
        }
    }
}

impl PlaylistSettings {
    /// Returns the currently selected wallpaper ID, if any.
    pub fn current(&self) -> Option<&str> {
        if self.items.is_empty() {
            return None;
        }
        let idx = self.current_index % self.items.len();
        Some(self.items[idx].as_str())
    }

    /// Check whether `interval_minutes` has elapsed since `last_switch_unix`.
    pub fn should_advance(&self, now_unix: i64) -> bool {
        if !self.enabled || self.items.len() < 2 {
            return false;
        }
        let interval_sec = (self.interval_minutes.max(1) as i64) * 60;
        now_unix.saturating_sub(self.last_switch_unix) >= interval_sec
    }

    /// Advance to the next wallpaper in the playlist (sequential or deterministic shuffle).
    /// Returns the newly selected wallpaper ID if the playlist is non-empty.
    pub fn advance(&mut self, now_unix: i64, seed: u64) -> Option<String> {
        if self.items.is_empty() {
            return None;
        }
        let len = self.items.len();
        if len == 1 {
            self.current_index = 0;
            self.last_switch_unix = now_unix;
            return Some(self.items[0].clone());
        }
        if self.shuffle {
            // Pick a pseudo-random index different from current_index.
            let mut h = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            h ^= h >> 33;
            let step = 1 + (h as usize % (len - 1));
            self.current_index = (self.current_index + step) % len;
        } else {
            self.current_index = (self.current_index + 1) % len;
        }
        self.last_switch_unix = now_unix;
        Some(self.items[self.current_index].clone())
    }
}

/// Day/Night scheduling mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DayNightMode {
    #[default]
    Fixed,
    Solar,
}

/// Day/Night wallpaper scheduling (mutually exclusive with Playlist).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayNightSettings {
    pub enabled: bool,
    pub mode: DayNightMode,
    pub day_wallpaper: String,
    pub night_wallpaper: String,
    /// Fixed mode day start in `HH:mm`.
    pub day_start: String,
    /// Fixed mode night start in `HH:mm`.
    pub night_start: String,
    /// Solar mode latitude in degrees (`-90..=90`).
    pub latitude: f64,
    /// Solar mode longitude in degrees (`-180..=180`).
    pub longitude: f64,
}

impl Default for DayNightSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: DayNightMode::Fixed,
            day_wallpaper: "kirschbluete".into(),
            night_wallpaper: "mondnacht".into(),
            day_start: "07:00".into(),
            night_start: "19:30".into(),
            latitude: 52.52,
            longitude: 13.405,
        }
    }
}

impl DayNightSettings {
    /// Parse `HH:mm` into minutes since midnight (`0..1440`).
    pub fn parse_hhmm(s: &str) -> Option<u32> {
        let t = NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()?;
        Some(t.hour() * 60 + t.minute())
    }

    /// Determine whether `minute_of_day` (`0..1440`) falls in the day window.
    /// Correctly handles overnight wrap (e.g. `day_start = "20:00"`, `night_start = "06:00"`).
    pub fn is_day_fixed(&self, minute_of_day: u32) -> bool {
        let day = Self::parse_hhmm(&self.day_start).unwrap_or(7 * 60);
        let night = Self::parse_hhmm(&self.night_start).unwrap_or(19 * 60 + 30);
        let m = minute_of_day % 1440;
        if day == night {
            return true;
        }
        if day < night {
            m >= day && m < night
        } else {
            // Overnight day window: wraps past midnight.
            m >= day || m < night
        }
    }

    /// Compute approximate solar elevation angle in degrees for a UTC/local `DateTime`.
    /// Uses standard NOAA low-precision solar position equations.
    pub fn solar_elevation_deg(lat_deg: f64, lon_deg: f64, dt_utc: &DateTime<chrono::Utc>) -> f64 {
        use chrono::Datelike;
        let doy = dt_utc.ordinal() as f64;
        let utc_hours =
            dt_utc.hour() as f64 + dt_utc.minute() as f64 / 60.0 + dt_utc.second() as f64 / 3600.0;

        // Fractional year in radians
        let gamma = 2.0 * PI / 365.0 * (doy - 1.0 + (utc_hours - 12.0) / 24.0);

        // Equation of time (minutes)
        let eqtime = 229.18
            * (0.000075 + 0.001868 * gamma.cos()
                - 0.032077 * gamma.sin()
                - 0.014615 * (2.0 * gamma).cos()
                - 0.040849 * (2.0 * gamma).sin());

        // Solar declination (radians)
        let decl = 0.006918 - 0.399912 * gamma.cos() + 0.070257 * gamma.sin()
            - 0.006758 * (2.0 * gamma).cos()
            + 0.000907 * (2.0 * gamma).sin()
            - 0.002697 * (3.0 * gamma).cos()
            + 0.00148 * (3.0 * gamma).sin();

        let time_offset = eqtime + 4.0 * lon_deg;
        let tst = utc_hours * 60.0 + time_offset; // true solar time in minutes
        let ha_deg = (tst / 4.0) - 180.0;
        let ha_rad = ha_deg.to_radians();
        let lat_rad = lat_deg.clamp(-90.0, 90.0).to_radians();

        let sin_zen = lat_rad.sin() * decl.sin() + lat_rad.cos() * decl.cos() * ha_rad.cos();
        let sin_zen = sin_zen.clamp(-1.0, 1.0);
        // Elevation = 90° - zenith = asin(sin_zen)
        sin_zen.asin().to_degrees()
    }

    /// Returns `true` if the sun is above the horizon (using -0.833° refraction threshold).
    pub fn is_day_solar(&self, dt_utc: &DateTime<chrono::Utc>) -> bool {
        Self::solar_elevation_deg(self.latitude, self.longitude, dt_utc) > -0.833
    }

    /// Choose the active wallpaper for the given local/UTC time.
    pub fn active_wallpaper(&self, now_local: &DateTime<Local>) -> &str {
        let is_day = match self.mode {
            DayNightMode::Fixed => {
                let minute = now_local.hour() * 60 + now_local.minute();
                self.is_day_fixed(minute)
            }
            DayNightMode::Solar => self.is_day_solar(&now_local.to_utc()),
        };
        if is_day {
            &self.day_wallpaper
        } else {
            &self.night_wallpaper
        }
    }
}

/// Global hotkey bindings stored as human-readable strings (e.g. `"Ctrl+Alt+Right"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyBindings {
    pub toggle_pause: String,
    pub next_wallpaper: String,
    pub prev_wallpaper: String,
    pub toggle_gallery: String,
}

impl Default for HotkeyBindings {
    fn default() -> Self {
        Self {
            toggle_pause: "Ctrl+Alt+P".into(),
            next_wallpaper: "Ctrl+Alt+Right".into(),
            prev_wallpaper: "Ctrl+Alt+Left".into(),
            toggle_gallery: "Ctrl+Alt+G".into(),
        }
    }
}

/// Persistent application settings stored in `%APPDATA%\HaemoASCII\settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub wallpaper: String,
    pub monitor_wallpapers: BTreeMap<String, String>,
    pub paused: bool,
    pub pause_on_fullscreen: bool,
    pub pause_when_covered: bool,
    pub pause_on_battery: bool,
    pub language: String,
    pub app_theme: String,
    pub fps_profile: String,
    pub custom_fps: u32,
    pub color_theme: ColorTheme,
    pub char_look: CharLook,
    pub post_effects: PostEffects,
    pub font_size: f32,
    pub speed: f32,
    #[serde(with = "pet_serde")]
    pub pet: PetKind,
    pub span: bool,
    pub embed_mode: String,
    pub playlist: PlaylistSettings,
    pub day_night: DayNightSettings,
    pub hotkeys: HotkeyBindings,
    pub lockscreen_auto: bool,
    pub user_network: bool,
    pub check_updates: bool,
    pub skipped_version: String,
    pub auto_restore_desktop: bool,
    pub overlay_widgets: bool,
    pub style_variant: String,
    pub wallpaper_values: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    pub layout: LayoutDoc,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            wallpaper: "kirschbluete".into(),
            monitor_wallpapers: BTreeMap::new(),
            paused: false,
            pause_on_fullscreen: true,
            pause_when_covered: true,
            pause_on_battery: true,
            language: "en".into(),
            app_theme: "dark".into(),
            fps_profile: "balanced".into(),
            custom_fps: 45,
            color_theme: ColorTheme::Original,
            char_look: CharLook::Ascii,
            post_effects: PostEffects::default(),
            font_size: 14.0,
            speed: 1.0,
            pet: PetKind::None,
            span: false,
            embed_mode: "auto".into(),
            playlist: PlaylistSettings::default(),
            day_night: DayNightSettings::default(),
            hotkeys: HotkeyBindings::default(),
            lockscreen_auto: false,
            user_network: false,
            check_updates: true,
            skipped_version: String::new(),
            auto_restore_desktop: true,
            overlay_widgets: false,
            style_variant: "detailed".into(),
            wallpaper_values: BTreeMap::new(),
            layout: LayoutDoc::default_layout(),
        }
    }
}

impl AppSettings {
    /// Returns the default settings path (`%APPDATA%\HaemoASCII\settings.json` on Windows).
    pub fn settings_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("HaemoASCII").join("settings.json")
    }

    /// Load settings from the default path, returning defaults if missing or unreadable.
    pub fn load() -> Self {
        Self::load_from(&Self::settings_path()).unwrap_or_default()
    }

    /// Load settings from an explicit path.
    pub fn load_from(path: &Path) -> Result<Self, String> {
        let data = fs::read_to_string(path).map_err(|e| format!("Failed to read settings: {e}"))?;
        serde_json::from_str(&data).map_err(|e| format!("Failed to parse settings: {e}"))
    }

    /// Atomically save settings to the default path using `.tmp` + rename.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::settings_path())
    }

    /// Atomically save settings to an explicit path via a sibling `.tmp` file + rename.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create settings directory: {e}"))?;
            }
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, json.as_bytes())
            .map_err(|e| format!("Failed to write temp settings file: {e}"))?;
        fs::rename(&tmp_path, path).map_err(|e| format!("Failed to replace settings file: {e}"))?;
        Ok(())
    }

    /// Target FPS derived from `fps_profile` (or `custom_fps` when set to `"custom"`).
    pub fn target_fps(&self) -> u32 {
        if self.fps_profile.eq_ignore_ascii_case("custom") {
            self.custom_fps.clamp(1, 144)
        } else {
            fps_for_profile(&self.fps_profile)
        }
    }

    /// Enable or disable playlist mode. Enabling playlist disables Day/Night.
    pub fn set_playlist_enabled(&mut self, enabled: bool) {
        self.playlist.enabled = enabled;
        if enabled {
            self.day_night.enabled = false;
        }
    }

    /// Enable or disable Day/Night mode. Enabling Day/Night disables playlist.
    pub fn set_day_night_enabled(&mut self, enabled: bool) {
        self.day_night.enabled = enabled;
        if enabled {
            self.playlist.enabled = false;
        }
    }

    /// Resolve the active wallpaper for a specific monitor ID (falling back to default).
    pub fn wallpaper_for_monitor(&self, monitor_id: &str) -> &str {
        self.monitor_wallpapers
            .get(monitor_id)
            .map(|s| s.as_str())
            .unwrap_or(&self.wallpaper)
    }
}

/// Current phase of the Pomodoro state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PomodoroPhase {
    #[default]
    Work,
    ShortBreak,
    LongBreak,
}

/// Pomodoro timer state machine (`work` / `short` / `long` / `rounds`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PomodoroState {
    pub work_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub rounds_before_long: u32,
    pub phase: PomodoroPhase,
    /// Completed work rounds in the current cycle.
    pub completed_rounds: u32,
    pub running: bool,
    pub elapsed_sec: f32,
}

impl Default for PomodoroState {
    fn default() -> Self {
        Self::new(25, 5, 15, 4)
    }
}

impl PomodoroState {
    pub fn new(work_min: u32, short_min: u32, long_min: u32, rounds: u32) -> Self {
        Self {
            work_minutes: work_min.max(1),
            short_break_minutes: short_min.max(1),
            long_break_minutes: long_min.max(1),
            rounds_before_long: rounds.max(1),
            phase: PomodoroPhase::Work,
            completed_rounds: 0,
            running: false,
            elapsed_sec: 0.0,
        }
    }

    pub fn phase_duration_sec(&self) -> f32 {
        let mins = match self.phase {
            PomodoroPhase::Work => self.work_minutes,
            PomodoroPhase::ShortBreak => self.short_break_minutes,
            PomodoroPhase::LongBreak => self.long_break_minutes,
        };
        (mins * 60) as f32
    }

    pub fn remaining_sec(&self) -> f32 {
        (self.phase_duration_sec() - self.elapsed_sec).max(0.0)
    }

    pub fn start(&mut self) {
        self.running = true;
    }

    pub fn pause(&mut self) {
        self.running = false;
    }

    pub fn toggle(&mut self) {
        self.running = !self.running;
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.phase = PomodoroPhase::Work;
        self.completed_rounds = 0;
        self.elapsed_sec = 0.0;
    }

    /// Advance the timer by `dt_sec`. Returns `Some(new_phase)` if a transition occurred.
    pub fn tick(&mut self, dt_sec: f32) -> Option<PomodoroPhase> {
        if !self.running || dt_sec <= 0.0 {
            return None;
        }
        self.elapsed_sec += dt_sec;
        let dur = self.phase_duration_sec();
        if self.elapsed_sec >= dur {
            self.elapsed_sec -= dur;
            let next = match self.phase {
                PomodoroPhase::Work => {
                    self.completed_rounds += 1;
                    if self
                        .completed_rounds
                        .is_multiple_of(self.rounds_before_long)
                    {
                        PomodoroPhase::LongBreak
                    } else {
                        PomodoroPhase::ShortBreak
                    }
                }
                PomodoroPhase::ShortBreak => PomodoroPhase::Work,
                PomodoroPhase::LongBreak => {
                    self.completed_rounds = 0;
                    PomodoroPhase::Work
                }
            };
            self.phase = next;
            return Some(next);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn atomic_save_load_roundtrip() {
        let dir =
            std::env::temp_dir().join(format!("haemoascii_settings_test_{}", std::process::id()));
        let path = dir.join("settings.json");

        let mut s = AppSettings {
            wallpaper: "matrix".into(),
            fps_profile: "high".into(),
            pet: PetKind::Cat,
            font_size: 16.5,
            ..Default::default()
        };
        s.monitor_wallpapers
            .insert("DISPLAY1".into(), "wald".into());
        s.set_playlist_enabled(true);

        s.save_to(&path).expect("save should succeed");
        assert!(!path.with_extension("json.tmp").exists());

        let loaded = AppSettings::load_from(&path).expect("load should succeed");
        assert_eq!(loaded.wallpaper, "matrix");
        assert_eq!(loaded.fps_profile, "high");
        assert_eq!(loaded.target_fps(), 60);
        assert_eq!(loaded.pet, PetKind::Cat);
        assert_eq!(loaded.font_size, 16.5);
        assert_eq!(loaded.wallpaper_for_monitor("DISPLAY1"), "wald");
        assert_eq!(loaded.wallpaper_for_monitor("UNKNOWN"), "matrix");
        assert!(loaded.playlist.enabled);
        assert!(!loaded.day_night.enabled);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fps_profiles_map_correctly() {
        assert_eq!(fps_for_profile("eco"), 15);
        assert_eq!(fps_for_profile("balanced"), 24);
        assert_eq!(fps_for_profile("smooth"), 30);
        assert_eq!(fps_for_profile("high"), 60);
        assert_eq!(fps_for_profile("unknown"), 24);
        assert_eq!(profile_for_fps(15), "eco");
        assert_eq!(profile_for_fps(24), "balanced");
        assert_eq!(profile_for_fps(30), "smooth");
        assert_eq!(profile_for_fps(60), "high");
    }

    #[test]
    fn day_night_fixed_and_overnight_wrap() {
        let mut dn = DayNightSettings {
            day_start: "07:00".into(),
            night_start: "19:30".into(),
            ..Default::default()
        };
        assert!(!dn.is_day_fixed(6 * 60 + 59));
        assert!(dn.is_day_fixed(7 * 60));
        assert!(dn.is_day_fixed(12 * 60));
        assert!(!dn.is_day_fixed(19 * 60 + 30));
        assert!(!dn.is_day_fixed(23 * 60));

        // Overnight wrap: day is 20:00 -> 06:00
        dn.day_start = "20:00".into();
        dn.night_start = "06:00".into();
        assert!(dn.is_day_fixed(21 * 60));
        assert!(dn.is_day_fixed(0));
        assert!(dn.is_day_fixed(5 * 60 + 59));
        assert!(!dn.is_day_fixed(6 * 60));
        assert!(!dn.is_day_fixed(12 * 60));
    }

    #[test]
    fn solar_elevation_sanity() {
        let noon_berlin = chrono::Utc.with_ymd_and_hms(2026, 6, 21, 11, 0, 0).unwrap();
        let midnight_berlin = chrono::Utc.with_ymd_and_hms(2026, 6, 21, 23, 0, 0).unwrap();
        let elev_noon = DayNightSettings::solar_elevation_deg(52.52, 13.405, &noon_berlin);
        let elev_night = DayNightSettings::solar_elevation_deg(52.52, 13.405, &midnight_berlin);
        assert!(
            elev_noon > 50.0,
            "expected high summer noon sun, got {elev_noon}"
        );
        assert!(
            elev_night < -10.0,
            "expected sun below horizon, got {elev_night}"
        );
    }

    #[test]
    fn playlist_rotation_and_mutual_exclusion() {
        let mut s = AppSettings::default();
        s.playlist.items = vec!["a".into(), "b".into(), "c".into()];
        s.playlist.interval_minutes = 10;
        s.set_playlist_enabled(true);
        assert!(s.playlist.enabled);
        assert!(!s.day_night.enabled);

        assert!(!s.playlist.should_advance(300));
        assert!(s.playlist.should_advance(600));
        assert_eq!(s.playlist.advance(600, 1), Some("b".into()));
        assert_eq!(s.playlist.advance(1200, 2), Some("c".into()));
        assert_eq!(s.playlist.advance(1800, 3), Some("a".into()));

        s.playlist.shuffle = true;
        let next = s.playlist.advance(2400, 42).unwrap();
        assert_ne!(next, "a");

        s.set_day_night_enabled(true);
        assert!(s.day_night.enabled);
        assert!(!s.playlist.enabled);
    }

    #[test]
    fn pomodoro_transitions() {
        let mut p = PomodoroState::new(1, 1, 2, 2);
        assert_eq!(p.phase, PomodoroPhase::Work);
        assert_eq!(p.tick(60.0), None); // paused

        p.start();
        assert_eq!(p.tick(30.0), None);
        assert!((p.remaining_sec() - 30.0).abs() < 1e-3);

        // Work 1 -> ShortBreak
        assert_eq!(p.tick(30.0), Some(PomodoroPhase::ShortBreak));
        assert_eq!(p.completed_rounds, 1);

        // ShortBreak -> Work 2
        assert_eq!(p.tick(60.0), Some(PomodoroPhase::Work));

        // Work 2 -> LongBreak
        assert_eq!(p.tick(60.0), Some(PomodoroPhase::LongBreak));
        assert_eq!(p.completed_rounds, 2);

        // LongBreak -> Work (resets cycle)
        assert_eq!(p.tick(120.0), Some(PomodoroPhase::Work));
        assert_eq!(p.completed_rounds, 0);

        p.pause();
        assert!(!p.running);
        p.reset();
        assert_eq!(p.elapsed_sec, 0.0);
        assert_eq!(p.phase, PomodoroPhase::Work);
    }
}
