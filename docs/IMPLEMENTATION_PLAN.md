# HaemoASCII Implementation Plan

## Milestones
1. **Wave 1 — Research & Foundation (Current)**
   - Audit `samet04/AsciiLive` (118 wallpapers, 13 categories, 13 tiles, 13 looks, 6 effects, 13 languages, Win32 desktop host, `.asciilive` schema).
   - Write required `docs/*.md`, `LICENSE`, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `CHANGELOG.md`, `AGENTS.md`.
   - Scaffold modular Cargo workspace (`crates/*`).
2. **Wave 2 — Core Engine & Renderer (Parallel: Agent 1 + Agent 2)**
   - `haemocore`: color, noise, RNG, themes, 13 character looks, 4×4 Bayer dithering, `.asciilive` schema, 13-language i18n.
   - `ascii-engine`: `CellGrid`, bitmap font + glyph atlas builder, all 118 built-in wallpaper definitions across 13 categories with procedural renderers, 5 interactive games, 13-tile layout renderer, desktop pets (cat & goldfish).
   - `renderer`: `wgpu` single-draw-call GPU shader (6 post-effects + glow) and `CpuRasterizer` fallback.
3. **Wave 3 — Platform, Settings, Audio, Media & Community**
   - `settings`: atomic JSON persistence, playlists, day/night solar scheduler, Pomodoro state machine, hotkeys.
   - `desktop`: Windows `Progman`/`WorkerW` embedder (`Classic`, `Raised`, `RaisedLayered`, `Window`), multi-monitor/span, fullscreen/covered/battery watcher, zero-hook mouse tracker, global hotkeys, tray icon, system stats, perf monitor, single-instance guard, screensaver CLI.
   - `audio`: 48-band Hann FFT spectrum analyzer.
   - `media`: photo/GIF import, procedural effects, GIF clip exporter.
   - `community`: validated static gallery client, SHA-256 verification, release update checker.
4. **Wave 4 — Native App UI, Tile Editor & Live Hosting**
   - `app`: `eframe`/`egui` native UI (library grid with previews, category filter, detail/properties drawer, interactive 13-tile drag/resize/snap editor, settings, playlist & day/night scheduler, community view, performance monitor), CLI modes (`--tray`, `--benchmark`, `--wallpaper`, `/s`, `/c`, `/p`), live desktop host thread.
5. **Wave 5 — Verification, Benchmarks, Packaging & GitHub Release**
   - `cargo fmt --check`, `cargo clippy`, `cargo test --workspace`.
   - `cargo build --release` + real `--benchmark` execution + binary/memory measurement.
   - Capture real rendered screenshots (`examples` / headless rasterizer) for README.
   - Create `scripts/package-portable.ps1` and build portable ZIP.
   - Create public GitHub repo `rajveersinh-is-dev/HaemoASCII`, configure CI, push verified code.
