# HaemoASCII Architecture

## Goals
HaemoASCII is a native Rust rewrite of AsciiLive engineered for minimal RAM, CPU, GPU, disk usage, and startup time while preserving core features and visual fidelity.

Unlike the original C# + WebView2 architecture (which spawns multiple Chromium renderer processes per monitor and gallery window), HaemoASCII executes:
- **Zero browser engines** for native wallpapers, editor, and gallery UI.
- **Single-draw-call GPU rendering** via `wgpu` + WGSL glyph atlas shader.
- **Bounded memory caches** and demand-driven allocation for inactive scenes, previews, and media.
- **Strict platform isolation** so core rendering, ASCII engine, tile editor logic, and settings compile and pass tests without Windows APIs.

## Workspace Layout

```text
HaemoASCII/
├── crates/
│   ├── haemocore/      # Core primitives: color, noise/RNG, themes, 13 character looks,
│   │                   #   4x4 Bayer dithering, .asciilive layout schema, 13-lang i18n
│   ├── ascii-engine/   # Cell grid buffer, 118 built-in wallpaper definitions (13 categories),
│   │                   #   procedural scene engines, 5 interactive games, 13-tile renderer,
│   │                   #   desktop pets (cat & goldfish), bitmap font & glyph atlas builder
│   ├── renderer/       # wgpu single-draw-call GPU renderer + WGSL shader (6 post-effects),
│   │                   #   headless CPU software rasterizer fallback for PNG/GIF capture & tests
│   ├── settings/       # AppSettings, Playlist, DayNight, Pomodoro, atomic JSON I/O, hotkey specs
│   ├── desktop/        # Windows integration: Progman/WorkerW (Classic/Raised/RaisedLayered),
│   │                   #   monitors, fullscreen/covered watcher, zero-hook mouse tracker,
│   │                   #   global hotkeys, tray icon, system stats, perf monitor, single instance
│   ├── audio/          # 48-band logarithmic FFT spectrum analyzer (Hann window, auto-gain)
│   ├── media/          # Photo/GIF import, procedural photo effects, GIF clip exporter
│   ├── community/      # Static community index validator, SHA-256 verification, release updater
│   └── app/            # Main executable `haemoascii`: native egui/wgpu UI, tile editor,
│                       #   live desktop wallpaper host loop, CLI flags, benchmark runner
├── docs/               # Architecture, parity, performance, compatibility, limitations, plan
├── benchmarks/         # Benchmark methodology and measured outputs
└── scripts/            # Build, check, and portable packaging scripts
```

## Rendering Pipeline

```mermaid
flowchart LR
    A["Scene / Tile / Pet Engine\n(ascii-engine)"] -->|"Typed cell buffer\n(char, fg, alpha)"| B["Look & Theme Mapper\n(haemocore)"]
    B -->|"Compact GPU buffer\n(u32 charIdx, u32 fgRGBA)"| C["wgpu Single-Draw-Call Shader\n(renderer)"]
    G["Precomputed Glyph Atlas\n(R8 texture)"] --> C
    C -->|"6 post-effects:\nscan, curve, chroma,\nvignette, grain, glitch"| D["Swapchain / Desktop HWND\n(or Headless Capture)"]
```

- Every frame writes into a **reused** `CellGrid` buffer (zero per-frame heap allocation once sized).
- The `renderer` uploads only the packed cell buffer (`cols * rows * 8 bytes`, e.g., `120 × 40 × 8 = 38.4 KB`) via `queue.write_buffer` and renders the entire screen with **1 instanced/fullscreen-triangle draw call**.
- Static wallpapers or paused states skip rendering entirely until input, resize, or configuration changes.

## Dependency Graph

- `haemocore` → `serde`, `serde_json`
- `ascii-engine` → `haemocore`, `chrono`
- `renderer` → `haemocore`, `ascii-engine`, `wgpu`, `bytemuck`
- `settings` → `haemocore`, `serde`, `serde_json`, `chrono`, `dirs`
- `desktop` → `haemocore`, `settings`, `windows` (Win32 target only)
- `audio` → `rustfft` (or compact pure-Rust radix-2 FFT with zero heavy deps)
- `media` → `haemocore`, `ascii-engine`, `image`
- `community` → `haemocore`, `serde`, `serde_json`, `sha2`, `ureq` (minimal blocking HTTP)
- `app` → all internal crates + `eframe`/`egui` + `winit` + `raw-window-handle`
