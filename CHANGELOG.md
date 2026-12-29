# Changelog

All notable changes to HaemoASCII are documented in this file.

## [0.1.0] - 2026-12-29
### Added
- Complete audit of `samet04/AsciiLive` v1.8.1 and documentation suite (`docs/*.md`).
- Modular 9-crate Rust workspace (`haemocore`, `ascii-engine`, `renderer`, `settings`, `desktop`, `audio`, `media`, `community`, `app`).
- Native `wgpu` single-draw-call ASCII cell renderer with WGSL glyph atlas shader and 6 post-processing effects plus CPU fallback rasterizer.
- 118 built-in procedural wallpapers across 13 categories, 5 interactive games, 13 character looks with 4×4 Bayer dithering, color themes, and desktop pets (cat & goldfish).
- 13-tile layout engine and interactive `egui` editor with `.asciilive` JSON import/export compatibility.
- Windows desktop hosting (`Progman`/`WorkerW` Classic, Raised, RaisedLayered, Window), multi-monitor & span mode, fullscreen/covered/battery watcher, zero-hook mouse tracker, global hotkeys, system tray, single-instance guard, system stats, and screensaver CLI support.
- 48-band Hann FFT audio spectrum analyzer, photo/GIF import & GIF clip export, community gallery validator, GitHub release update checker, and 13-language localization.
- Native `egui`/`wgpu` gallery & settings UI plus headless `--benchmark` runner and portable ZIP packaging script.
