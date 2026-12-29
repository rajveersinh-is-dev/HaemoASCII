# HaemoASCII Performance Plan

## Resource Budgets (Target Aspirations)

These are **engineering targets**, not measured claims. Actual measured results are recorded in `benchmarks/RESULTS.md` after building the release binary.

| Workload | Private RAM Target | Idle CPU Target | Frame Time Target (1080p) |
| --- | --- | --- | --- |
| App idle / paused | < 25 MB | < 0.2% | N/A (0 draws/s) |
| Static / slow wallpaper (15 FPS) | < 45 MB | < 1.5% | < 2.0 ms |
| Animated wallpaper (24 FPS default) | < 55 MB | < 3.0% | < 2.5 ms |
| Animated wallpaper (60 FPS max) | < 65 MB | < 6.0% | < 4.0 ms |
| Fullscreen app active | < 45 MB | < 0.2% | 0 draws/s (paused) |
| Gallery + Editor UI open | < 90 MB | < 4.0% | < 8.0 ms |
| Release binary size (stripped) | < 18 MB | — | — |

## Why This Should Outperform WebView2
1. No Chromium/WebView2 runtime processes (AsciiLive spawns browser + GPU + renderer + utility processes per window).
2. Single-draw-call GPU shader reading a packed `cols * rows` cell buffer instead of DOM/canvas/JS GC overhead.
3. Reused `CellGrid` buffers with zero per-frame allocations in steady state.
4. Built-in `--benchmark` CLI mode for reproducible, automated headless measurements of:
   - Startup time to first rendered frame.
   - Cell generation latency across representative wallpapers (simple, complex 3D, particles, tiles, games).
   - Memory footprint of `CellGrid`, glyph atlas, and renderer state.
   - Throughput (frames/sec) of the software rasterizer and scene engine.

## Benchmarking Methodology
1. Build with `cargo build --release`.
2. Run `target/release/haemoascii.exe --benchmark` to measure deterministic headless scene generation, atlas rendering, and CPU rasterization across 100–500 frames per profile.
3. Measure actual process working set, private bytes, and binary size on Windows 11 Build 22631 via PowerShell (`Get-Process` / `Get-Item`).
4. Never fabricate or extrapolate comparative numbers for AsciiLive unless actually measured side-by-side on the same machine.
