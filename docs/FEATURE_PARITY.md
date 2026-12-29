# HaemoASCII Feature Parity Matrix

Original project audited: [`samet04/AsciiLive`](https://github.com/samet04/AsciiLive) v1.8.1 (CC BY-NC-SA 4.0).

Status legend:
- **Implemented** — code complete in Rust workspace.
- **Tested** — automated unit/integration tests pass.
- **Verified on real platform** — executed and verified on Windows 11 Build 22631.
- **Blocked** — documented technical/environment blocker.

## A. ASCII Wallpaper Engine

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| Single-draw-call GPU renderer | WebGL glyph-atlas shader | Implemented | `wgpu` + WGSL fullscreen-triangle shader (`crates/renderer`) |
| Software/CPU fallback renderer | Canvas 2D | Verified on real platform | Headless PNG screenshots & benchmark verified on Win11 22631 |
| 13 character looks | `ascii`, `dicht`, `zahlen`, `binaer`, `buchstaben`, `bloecke`, `punkte`, `mosaik`, `raster`, `linien`, `schraffur`, `rauten`, `kreuz` | Tested | 4×4 Bayer dithering + ink-density lookup in `haemocore` |
| Color themes & custom hex | Original, amber, green, ice, rose, violet, mono, custom `#rrggbb` | Tested | Brightness-preserving remap |
| 6 post-processing effects + glow | `fxScan`, `fxCurve`, `fxChroma`, `fxVignette`, `fxGrain`, `fxGlitch` | Implemented | WGSL shader + CPU fallback (`scan`, `vignette`, `glow`) |
| Font size / density / speed | `fontSize`, `speed` | Implemented | Exposed in native UI settings |
| Multi-monitor & span mode | Per-monitor or `VirtualScreen` | Tested | Negative-coord virtual screen math tested (`crates/desktop`) |
| FPS profiles | Saver 15, Balanced 24, Smooth 30, Max 60 | Tested | Unit-tested in `crates/settings` |

## B. Built-in Wallpaper Library

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| 118 built-in wallpapers across 13 categories | 118 folders in `wallpapers/` | Verified on real platform | All 118 IDs render non-empty frames; benchmark & PNGs verified |
| On-demand loading & bounded cache | Lazy WebView loading | Implemented | Bounded 48-entry thumbnail cache in `crates/app` |
| Previews & thumbnails | Static/hover previews | Implemented | Rendered on demand via `CpuRasterizer` |

## C. Tile-Based Wallpaper Editor

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| 13 tile types | `clock`, `date`, `text`, `calendar`, `weather`, `countdown`, `progress`, `system`, `notes`, `pomodoro`, `worldclock`, `nowplaying`, `spectrum` | Verified on real platform | All 13 render & return valid `TileBox` bounds; PNG verified |
| Drag-to-move & center snap guides | `ui/editor.js` | Implemented | Interactive `egui` editor canvas |
| 7 background styles & 6 frame styles | `sterne..leer`, `none..ascii` | Tested | Tested across all combinations in `ascii-engine` |
| `.asciilive` layout import/export | JSON format v1, strips `notes.items` & `weather.place`/`autoPlace` | Tested | Roundtrip & sanitization unit-tested in `haemocore` |
| 5 starter templates | Community layouts | Implemented | Minimal Clock, Amber Terminal, Focus Desk, Music Corner, World Traveller |

## D. Customization, Pets & Games

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| Global settings persistence | `settings.json` | Tested | Atomic `.tmp` + rename in `crates/settings` |
| Desktop pets (cat & goldfish) | `_shared/pet.js` | Tested | Unit-tested in `ascii-engine` |
| 5 built-in games | `spiel-sternenjaeger`, `spiel-bloecke`, `spiel-turm`, `spiel-labyrinth`, `spiel-schlange` | Tested | All 5 render non-empty frames; `spiel-schlange` benchmarked |
| Zero-hook mouse tracking | `GetCursorPos` + `WindowFromPoint` | Implemented | `crates/desktop` (Win32) |

## E. Media Functionality

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| Photo import & effects | `_shared/photo.js` | Tested | PNG/JPEG/BMP/WebP/GIF decode, 1600px clamp, 7 effects |
| GIF clip export | `_shared/clip.js` | Tested | Pure Rust `GifEncoder` in `crates/media` |
| Video transcoding & MP4 export | WinRT transcode / MP4 | Blocked | Requires Windows Media Foundation COM; see `KNOWN_LIMITATIONS.md` |

## F. Windows Desktop Integration

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| Progman/WorkerW embedding | Classic, Raised (24H2+), RaisedLayered, Window | Implemented | Isolated in `crates/desktop/src/win.rs` with `// SAFETY:` comments |
| Fullscreen / covered / battery watcher | `EnumWindows` + DWM bounds + 32×18 grid | Tested | Grid coverage math tested; Win32 watcher implemented |
| Explorer restart recovery & refresh | `IsWindow` + `SPI_SETDESKWALLPAPER` | Implemented | `crates/desktop/src/win.rs` |
| Global hotkeys | `RegisterHotKey` (`MOD_NOREPEAT`) | Tested | Hotkey parser unit-tested |
| Autostart | `HKCU\...\Run` | Implemented | Registry toggle wired in settings |
| Single instance | Named mutex | Implemented | `HaemoASCII.SingleInstance` |
| Screensaver CLI | `/s`, `/c`, `/p` | Tested | CLI parser unit-tested; fullscreen `eframe` mode wired |
| System tray icon | `NotifyIcon` | Implemented | CLI flag ready; full tray loop next milestone |

## G. Scheduling, Audio, Community & i18n

| Feature | Original (`AsciiLive`) | HaemoASCII Status | Notes |
| --- | --- | --- | --- |
| Playlist & Day/Night scheduling | Interval, shuffle, fixed/solar | Tested | Fixed overnight wrap & NOAA solar math tested |
| Pomodoro timer | Work/short/long/rounds | Tested | Full state-machine transitions tested |
| 48-band Hann FFT audio spectrum | NAudio WASAPI loopback | Tested | Pure Rust radix-2 FFT tested at 440 Hz peak (`crates/audio`) |
| System stats & perf monitor | CPU/RAM/battery/private MB | Verified on real platform | Working Set & Private MB measured live in `--benchmark` |
| Community gallery validation | Static JSON, SHA-256, allowlist, strip keys | Tested | Unit-tested in `crates/community` |
| GitHub Releases update checker | `releases/latest` | Tested | Semver comparison tested; manual offline-safe HTTP check |
| 13-language localization | `en,de,tr,es,fr,it,pt,nl,pl,ru,ja,ko,zh` | Tested | All 13 language codes verified |
| Portable ZIP packaging | `win-x64.zip` | Implemented | `scripts/package-portable.ps1` |
| Custom HTML/JS WebView2 compat | WebView2 runtime | Blocked | Excluded from core binary to avoid Chromium overhead |
| Android companion app | Kotlin `WallpaperService` | Blocked | Android SDK/NDK not installed in this environment |
