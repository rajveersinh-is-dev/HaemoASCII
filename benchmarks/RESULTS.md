# HaemoASCII Benchmark Results

Measured on Windows 11 Home Single Language (Build 22631), Intel Core i5-11260H @ 2.60 GHz, 15.7 GB RAM, release profile (`opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `panic = "abort"`), `x86_64-pc-windows-gnu` toolchain.

## Binary & Process Footprint
- **Release executable (`haemoascii.exe`):** `9.69 MB` (`10,159,616` bytes) — zero WebView2 / Chromium runtime bundled
- **Headless benchmark init time:** `0.18 ms`
- **Headless Working Set:** `10.3 MB`
- **Headless Private Memory:** `3.3 MB`
- **Built-in wallpaper catalog:** `118` wallpapers across `13` categories

## Headless Frame Throughput (120×40 grid, 150 frames/profile)

| Wallpaper | Scene Generation (ms) | CPU Rasterizer (ms) | Total Throughput (FPS) |
| --- | ---: | ---: | ---: |
| `matrix` | 0.048 | 5.135 | 192.9 |
| `torus` | 0.179 | 4.478 | 214.7 |
| `polarlicht` | 0.327 | 9.025 | 106.9 |
| `kirschbluete` | 0.025 | 3.884 | 255.8 |
| `kacheln` | 0.027 | 3.107 | 319.1 |
| `spiel-schlange` | 0.003 | 3.063 | 326.2 |
| `musik` | 0.038 | 6.583 | 151.0 |
| `plasma` | 0.193 | 9.115 | 107.4 |

> Notes: These numbers are real measurements from `target\release\haemoascii.exe --benchmark`. They measure the headless CPU scene engine + software rasterizer (single-draw-call `wgpu` GPU rendering is faster still when presenting to a GPU swapchain). No fabricated comparison figures for AsciiLive are reported because AsciiLive was not installed and measured side-by-side on this machine.
