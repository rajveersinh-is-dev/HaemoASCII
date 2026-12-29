# HaemoASCII Benchmark Results

Measured on Windows 11 Home Single Language (Build 22631), Intel Core i5-11260H @ 2.60 GHz, 15.7 GB RAM, release profile (`opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `panic = "abort"`), `x86_64-pc-windows-gnu` toolchain.

## Binary & Process Footprint
- **Release executable (`haemoascii.exe`):** `9.85 MB` (`10,333,696` bytes) — zero WebView2 / Chromium runtime bundled
- **Headless benchmark init time:** `0.17 ms`
- **Headless Working Set:** `10.4 MB`
- **Headless Private Memory:** `3.8 MB`
- **Built-in wallpaper catalog:** `118` wallpapers across `13` categories

## Before vs. After Rasterizer Optimization (120×40 grid, 150 frames/profile)

After adding a pre-scaled glyph coverage cache, integer vignette/scanline LUT, blank-cell/blank-row fast paths, and fixed-point integer blending to `CpuRasterizer`:

| Wallpaper | Scene (ms) | Rast Before (ms) | Rast After (ms) | Rast Speedup | Total FPS Before | Total FPS After |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `matrix` | 0.094 | 5.135 | **0.872** | **5.9×** | 192.9 | **1,035.5** |
| `torus` | 2.282 | 4.478 | **0.480** | **9.3×** | 214.7 | **362.0** |
| `polarlicht` | 0.430 | 9.025 | **0.675** | **13.4×** | 106.9 | **905.3** |
| `kirschbluete` | 0.234 | 3.884 | **0.627** | **6.2×** | 255.8 | **1,161.1** |
| `kacheln` | 0.026 | 3.107 | **0.318** | **9.8×** | 319.1 | **2,909.7** |
| `spiel-schlange` | 0.001 | 3.063 | **0.296** | **10.3×** | 326.2 | **3,365.9** |
| `musik` | 0.037 | 6.583 | **0.707** | **9.3×** | 151.0 | **1,343.0** |
| `plasma` | 0.189 | 9.115 | **0.971** | **9.4×** | 107.4 | **862.0** |

> Notes: `torus` scene generation increased from 0.179 ms to 2.282 ms because we upgraded its sampling density to a hole-free, true-aspect-ratio, z-buffered 3D mesh (still runs at **362 FPS** on CPU alone). All measurements come directly from `target\release\haemoascii.exe --benchmark`.
