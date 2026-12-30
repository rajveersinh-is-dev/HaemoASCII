# HaemoASCII

A high-performance, native **Rust** remake of [AsciiLive](https://github.com/samet04/AsciiLive) engineered for minimal RAM, CPU, GPU, disk usage, and startup time — with **zero WebView2 / Chromium browser engines** in the core binary.

![Matrix](docs/preview_matrix.gif)

## Real Previews

| Gargantua Black Hole (`schwarzes-loch`) | Mountain Lake (`bergsee`) |
| :---: | :---: |
| ![Black Hole](docs/preview_blackhole.gif) | ![Bergsee](docs/preview_bergsee.gif) |

| Cherry Blossom (`kirschbluete`) | Synthwave (`synthwave`) |
| :---: | :---: |
| ![Kirschbluete](docs/preview_kirschbluete.gif) | ![Synthwave](docs/preview_synthwave.gif) |

| 3D ASCII Torus | 13-Tile Layout Engine (`kacheln`) |
| :---: | :---: |
| ![Torus](docs/preview_torus.gif) | ![Kacheln](docs/preview_kacheln.gif) |

*(All animated previews above were rendered directly by `haemoascii.exe --render-preview <id> <out.gif>`.)*

## Features

- **118 Built-in Wallpapers across 13 Categories** — Pure Rust procedural engines reproducing AsciiLive's full wallpaper ID catalog (Landscapes, Cozy, Japan, City & Sci-Fi, Nature, Terminal, Showcase/3D, Games, Drawings, Festive, Live & Interactive, Mouse-Interactive, Animations).
- **Single-Draw-Call GPU Renderer + CPU Fallback** — `wgpu` + WGSL glyph-atlas fullscreen shader with 6 post-processing effects (`scanlines`, `CRT curvature`, `chromatic aberration`, `vignette`, `film grain`, `glitch`) plus `glow`, and a headless `CpuRasterizer` for PNG/GIF export and CI.
- **13 Character Looks & Color Themes** — `ascii`, `dicht`, `zahlen`, `binaer`, `buchstaben`, `bloecke`, `punkte`, `mosaik`, `raster`, `linien`, `schraffur`, `rauten`, `kreuz` with 4×4 Bayer dithering, plus Original, Amber, Matrix Green, Ice Blue, Rosé, Violet, Mono, and custom hex themes.
- **13-Tile Layout Engine & Interactive Editor** — `clock`, `date`, `text`, `calendar`, `weather`, `countdown`, `progress`, `system`, `notes`, `pomodoro`, `worldclock`, `nowplaying`, `spectrum` with drag-to-move, center snap guides, 7 background styles, 6 frame styles, 5 built-in templates, and `.asciilive` JSON import/export (stripping personal fields on export).
- **Desktop Pets & 5 Built-in Games** — Interactive ASCII cat and goldfish overlays, plus `spiel-schlange`, `spiel-bloecke`, `spiel-turm`, `spiel-labyrinth`, and `spiel-sternenjaeger`.
- **Windows Desktop Integration** — `Progman`/`WorkerW` embedder (`Classic`, `Raised` for Win11 24H2+, `RaisedLayered`, `Window`), multi-monitor & span bounds, fullscreen / ≥96% covered / battery-aware pausing, zero-hook mouse polling, global hotkeys, single-instance guard, autostart registry toggle, system stats, performance monitor, and screensaver CLI (`/s`, `/c`, `/p`).
- **Audio, Media & Community** — Pure-Rust 48-band Hann FFT spectrum analyzer (`crates/audio`), photo/GIF import & GIF clip export (`crates/media`), static community gallery validator with SHA-256 verification & privileged-key stripping (`crates/community`), and manual GitHub release update checker.
- **13 Languages** — `en`, `de`, `tr`, `es`, `fr`, `it`, `pt`, `nl`, `pl`, `ru`, `ja`, `ko`, `zh`.

## Measured Performance

Measured on Windows 11 Build 22631 (Intel Core i5-11260H @ 2.60 GHz, 15.7 GB RAM), release build (`opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `panic = "abort"`):

- **Release binary size:** `9.69 MB` (`haemoascii.exe`)
- **Headless init time:** `0.18 ms`
- **Headless Working Set:** `10.3 MB` (**Private Memory:** `3.3 MB`)
- **Scene + CPU Rasterizer throughput (120×40 grid):**

| Wallpaper | Scene (ms) | CPU Rast (ms) | FPS |
| --- | ---: | ---: | ---: |
| `spiel-schlange` | 0.003 | 3.063 | 326.2 |
| `kacheln` | 0.027 | 3.107 | 319.1 |
| `kirschbluete` | 0.025 | 3.884 | 255.8 |
| `torus` | 0.179 | 4.478 | 214.7 |
| `matrix` | 0.048 | 5.135 | 192.9 |
| `musik` | 0.038 | 6.583 | 151.0 |
| `plasma` | 0.193 | 9.115 | 107.4 |
| `polarlicht` | 0.327 | 9.025 | 106.9 |

See [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md) for methodology and details.

## Building & Testing

```sh
# Run unit tests across all 9 crates
cargo test --workspace

# Build optimized release binary
cargo build --release --bin haemoascii

# Run headless benchmark
.\target\release\haemoascii.exe --benchmark

# Render a preview PNG of any wallpaper (or kacheln layout)
.\target\release\haemoascii.exe --render-preview polarlicht preview.png

# Package portable Windows ZIP
.\scripts\package-portable.ps1 -Version 0.1.0
```

## CLI Flags

- `--wallpaper <id>` — start with a specific built-in wallpaper ID.
- `--benchmark [--quick]` — run reproducible headless performance benchmarks.
- `--render-preview <id> <out.png>` — render any wallpaper to PNG.
- `/s`, `/c`, `/p <hwnd>` — Windows screensaver modes.
- `--tray` — tray startup mode flag.

## Architecture

Modular 9-crate Rust workspace: `haemocore`, `ascii-engine`, `renderer`, `settings`, `desktop`, `audio`, `media`, `community`, and `app`. See [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Documentation

- [`docs/FEATURE_PARITY.md`](docs/FEATURE_PARITY.md) — Feature inventory & honest verification status.
- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — Workspace & rendering pipeline architecture.
- [`docs/PERFORMANCE_PLAN.md`](docs/PERFORMANCE_PLAN.md) — Resource budgets & benchmarking methodology.
- [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) — OS, GPU, DPI, and multi-monitor notes.
- [`docs/KNOWN_LIMITATIONS.md`](docs/KNOWN_LIMITATIONS.md) — Genuine current limitations.
- [`docs/IMPLEMENTATION_PLAN.md`](docs/IMPLEMENTATION_PLAN.md) — Milestones & roadmap.

## Known Limitations

- Custom HTML/JS AsciiLive wallpapers requiring WebView2 are intentionally excluded from the core browser-free binary.
- Arbitrary MP4/MOV/MKV video transcoding and MP4 clip recording (Windows Media Foundation COM) are not yet implemented; PNG/JPEG/BMP/WebP/GIF import and GIF clip export work in pure Rust.
- Android companion app is not built in this environment (no Android SDK/NDK installed).

## License & Attribution

Licensed under **Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International (CC BY-NC-SA 4.0)**. See [`LICENSE`](LICENSE).

HaemoASCII is an independent Rust reimplementation inspired by [AsciiLive](https://github.com/samet04/AsciiLive) (`samet04/AsciiLive`, CC BY-NC-SA 4.0). It is not the official AsciiLive project and is not endorsed by its author.
