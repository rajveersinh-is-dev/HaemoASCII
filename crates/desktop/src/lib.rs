pub mod win;

use haemocore::{MouseState, SystemSnapshot};

/// Desktop wallpaper embedding strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmbedMode {
    #[default]
    Auto,
    Classic,
    Raised,
    RaisedLayered,
    Window,
}

impl EmbedMode {
    pub fn from_str_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "classic" => Self::Classic,
            "raised" => Self::Raised,
            "raised_layered" | "raisedlayered" => Self::RaisedLayered,
            "window" => Self::Window,
            _ => Self::Auto,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Classic => "classic",
            Self::Raised => "raised",
            Self::RaisedLayered => "raised_layered",
            Self::Window => "window",
        }
    }
}

/// Axis-aligned rectangle in virtual desktop pixels (supports negative coordinates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub const fn is_empty(self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    pub fn covers(self, other: Rect) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }
}

/// Information about a single display monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub id: String,
    pub bounds: Rect,
    pub work_area: Rect,
    pub primary: bool,
    pub dpi: u32,
}

/// Compute the bounding virtual-screen rectangle spanning all monitors (including negative coords).
pub fn virtual_screen_from_monitors(monitors: &[MonitorInfo]) -> Rect {
    if monitors.is_empty() {
        return Rect::new(0, 0, 1920, 1080);
    }
    let mut left = i32::MAX;
    let mut top = i32::MAX;
    let mut right = i32::MIN;
    let mut bottom = i32::MIN;
    for m in monitors {
        left = left.min(m.bounds.left);
        top = top.min(m.bounds.top);
        right = right.max(m.bounds.right);
        bottom = bottom.max(m.bounds.bottom);
    }
    Rect::new(left, top, right, bottom)
}

pub const COVERAGE_GRID_COLS: usize = 32;
pub const COVERAGE_GRID_ROWS: usize = 18;
pub const COVERAGE_THRESHOLD: f32 = 0.96;

/// Sample a `32x18` grid across `monitor` and return the fraction (`0.0..=1.0`)
/// covered by at least one rectangle in `windows`.
pub fn compute_grid_coverage(monitor: Rect, windows: &[Rect]) -> f32 {
    if monitor.is_empty() || windows.is_empty() {
        return 0.0;
    }
    let w = monitor.width() as f32;
    let h = monitor.height() as f32;
    let mut covered = 0usize;
    let total = COVERAGE_GRID_COLS * COVERAGE_GRID_ROWS;

    for row in 0..COVERAGE_GRID_ROWS {
        let py = monitor.top + (((row as f32 + 0.5) / COVERAGE_GRID_ROWS as f32) * h) as i32;
        for col in 0..COVERAGE_GRID_COLS {
            let px = monitor.left + (((col as f32 + 0.5) / COVERAGE_GRID_COLS as f32) * w) as i32;
            if windows.iter().any(|r| r.contains(px, py)) {
                covered += 1;
            }
        }
    }
    covered as f32 / total as f32
}

/// Returns `true` when grid coverage meets or exceeds the 96% pause threshold.
pub fn is_desktop_covered(monitor: Rect, windows: &[Rect]) -> bool {
    compute_grid_coverage(monitor, windows) >= COVERAGE_THRESHOLD
}

/// Screen-saver & CLI startup arguments.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScreenSaverArgs {
    pub screensaver: bool,
    pub configure: bool,
    pub preview_hwnd: Option<isize>,
    pub tray: bool,
    pub dev: bool,
    pub benchmark: bool,
    pub quick: bool,
    pub wallpaper: Option<String>,
    pub render_preview: Option<(String, String)>,
}

impl ScreenSaverArgs {
    pub fn parse_env() -> Self {
        Self::parse(std::env::args().skip(1))
    }

    pub fn parse<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut out = Self::default();
        let list: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
        let mut i = 0;
        while i < list.len() {
            let raw = list[i].as_str();
            let lower = raw.to_ascii_lowercase();
            match lower.as_str() {
                "/s" | "-s" => out.screensaver = true,
                "/c" | "-c" => out.configure = true,
                "/p" | "-p" => {
                    if let Some(next) = list.get(i + 1) {
                        out.preview_hwnd = next.trim().parse::<isize>().ok();
                        i += 1;
                    } else {
                        out.preview_hwnd = Some(0);
                    }
                }
                "--tray" => out.tray = true,
                "--dev" => out.dev = true,
                "--benchmark" => out.benchmark = true,
                "--quick" => out.quick = true,
                "--wallpaper" => {
                    if let Some(id) = list.get(i + 1) {
                        out.wallpaper = Some(id.clone());
                        i += 1;
                    }
                }
                "--render-preview" => {
                    if let (Some(id), Some(path)) = (list.get(i + 1), list.get(i + 2)) {
                        out.render_preview = Some((id.clone(), path.clone()));
                        i += 2;
                    }
                }
                other => {
                    // Handle Windows `/c:1234` and `/p:1234` compact forms.
                    if other.starts_with("/c:") {
                        out.configure = true;
                    } else if let Some(rest) = other.strip_prefix("/p:") {
                        out.preview_hwnd = rest.trim().parse::<isize>().ok();
                    }
                }
            }
            i += 1;
        }
        out
    }
}

/// Modifier flags matching Win32 `MOD_*` constants.
pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

/// Parsed global hotkey specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeySpec {
    pub modifiers: u32,
    pub vk: u32,
}

/// Parse a human-readable hotkey string like `"Ctrl+Alt+Right"` or `"Win+Shift+P"`.
pub fn parse_hotkey(spec: &str) -> Option<HotkeySpec> {
    let mut modifiers = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;

    for token in spec.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()) {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= MOD_CONTROL,
            "alt" => modifiers |= MOD_ALT,
            "shift" => modifiers |= MOD_SHIFT,
            "win" | "super" | "meta" => modifiers |= MOD_WIN,
            key => {
                if vk.is_some() {
                    return None;
                }
                vk = parse_vk(key);
                vk?;
            }
        }
    }

    Some(HotkeySpec { modifiers, vk: vk? })
}

fn parse_vk(key: &str) -> Option<u32> {
    if key.len() == 1 {
        let ch = key.as_bytes()[0].to_ascii_uppercase();
        if ch.is_ascii_alphanumeric() {
            return Some(ch as u32);
        }
    }
    match key {
        "left" => Some(0x25),
        "up" => Some(0x26),
        "right" => Some(0x27),
        "down" => Some(0x28),
        "space" => Some(0x20),
        "enter" | "return" => Some(0x0D),
        "tab" => Some(0x09),
        "esc" | "escape" => Some(0x1B),
        "backspace" => Some(0x08),
        "delete" | "del" => Some(0x2E),
        "home" => Some(0x24),
        "end" => Some(0x23),
        "pageup" | "pgup" => Some(0x21),
        "pagedown" | "pgdn" => Some(0x22),
        k if k.starts_with('f') => {
            let n: u32 = k[1..].parse().ok()?;
            if (1..=24).contains(&n) {
                Some(0x6F + n) // VK_F1 = 0x70
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Process resource usage snapshot.
#[derive(Debug, Clone, Copy, Default)]
pub struct PerfSnapshot {
    pub cpu_pct: f32,
    pub working_set_mb: f32,
    pub private_mb: f32,
}

/// Visibility evaluation result for pause-on-fullscreen / covered / battery logic.
#[derive(Debug, Clone, Copy, Default)]
pub struct VisibilityState {
    pub on_battery: bool,
    pub fullscreen: bool,
    pub covered: bool,
    pub coverage_ratio: f32,
}

impl VisibilityState {
    pub fn should_pause(
        &self,
        pause_fullscreen: bool,
        pause_covered: bool,
        pause_battery: bool,
    ) -> bool {
        (pause_fullscreen && self.fullscreen)
            || (pause_covered && self.covered)
            || (pause_battery && self.on_battery)
    }
}

/// Action triggered by the Windows system tray icon or context menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenGallery,
    TogglePause,
    NextWallpaper,
    Exit,
}

/// Re-exports of platform implementations (Win32 on Windows, stubs elsewhere).
pub use win::{
    enumerate_monitors, find_and_focus_window, refresh_system_wallpaper, set_dwm_dark_titlebar,
    show_and_focus_window, trim_working_set, virtual_screen, Autostart, DesktopCanvasWindow,
    DesktopEmbedder, HotkeyManager, MouseTracker, PerfMonitor, SingleInstance, SystemStats,
    SystemTray, VisibilityWatcher,
};

#[allow(dead_code)]
fn _use_core_types(_: MouseState, _: SystemSnapshot) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_args_parse_correctly() {
        let args = ScreenSaverArgs::parse([
            "/s",
            "--tray",
            "--dev",
            "--benchmark",
            "--quick",
            "--wallpaper",
            "matrix",
            "--render-preview",
            "kirschbluete",
            "out.png",
        ]);
        assert!(args.screensaver);
        assert!(args.tray);
        assert!(args.dev);
        assert!(args.benchmark);
        assert!(args.quick);
        assert_eq!(args.wallpaper.as_deref(), Some("matrix"));
        assert_eq!(
            args.render_preview,
            Some(("kirschbluete".into(), "out.png".into()))
        );

        let preview = ScreenSaverArgs::parse(["/p", "123456"]);
        assert_eq!(preview.preview_hwnd, Some(123456));

        let cfg = ScreenSaverArgs::parse(["/c:987"]);
        assert!(cfg.configure);
    }

    #[test]
    fn hotkey_parsing() {
        let hk = parse_hotkey("Ctrl+Alt+Right").unwrap();
        assert_eq!(hk.modifiers, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT);
        assert_eq!(hk.vk, 0x27);

        let hk2 = parse_hotkey("Win+Shift+F5").unwrap();
        assert_eq!(hk2.modifiers, MOD_WIN | MOD_SHIFT | MOD_NOREPEAT);
        assert_eq!(hk2.vk, 0x74);

        let hk3 = parse_hotkey("ctrl+alt+p").unwrap();
        assert_eq!(hk3.vk, b'P' as u32);

        assert!(parse_hotkey("Ctrl+Alt+").is_none());
        assert!(parse_hotkey("Ctrl+UnknownKey").is_none());
        assert!(parse_hotkey("A+B").is_none());
    }

    #[test]
    fn grid_coverage_math() {
        let monitor = Rect::new(0, 0, 1920, 1080);
        assert_eq!(compute_grid_coverage(monitor, &[]), 0.0);
        assert!(!is_desktop_covered(monitor, &[]));

        // Full cover
        assert_eq!(compute_grid_coverage(monitor, &[monitor]), 1.0);
        assert!(is_desktop_covered(monitor, &[monitor]));

        // Half cover
        let left_half = Rect::new(0, 0, 960, 1080);
        let ratio = compute_grid_coverage(monitor, &[left_half]);
        assert!((ratio - 0.5).abs() < 0.05, "expected ~0.5, got {ratio}");
        assert!(!is_desktop_covered(monitor, &[left_half]));

        // Two halves cover everything
        let right_half = Rect::new(960, 0, 1920, 1080);
        assert!(is_desktop_covered(monitor, &[left_half, right_half]));
    }

    #[test]
    fn virtual_screen_handles_negative_coords() {
        let monitors = vec![
            MonitorInfo {
                id: "L".into(),
                bounds: Rect::new(-1920, -200, 0, 880),
                work_area: Rect::new(-1920, -200, 0, 840),
                primary: false,
                dpi: 96,
            },
            MonitorInfo {
                id: "R".into(),
                bounds: Rect::new(0, 0, 2560, 1440),
                work_area: Rect::new(0, 0, 2560, 1400),
                primary: true,
                dpi: 120,
            },
        ];
        let vs = virtual_screen_from_monitors(&monitors);
        assert_eq!(vs, Rect::new(-1920, -200, 2560, 1440));
    }
}
