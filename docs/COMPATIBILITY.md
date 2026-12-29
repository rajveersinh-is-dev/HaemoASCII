# HaemoASCII Compatibility

## Target Operating Systems
- **Windows 11 (23H2 / Build 22631)** — Primary development & verification environment.
- **Windows 11 (24H2+ / Build 26100+)** — Supported via `EmbedMode::Raised` and `EmbedMode::RaisedLayered` Progman/WorkerW layout (requires verification on a 24H2+ host).
- **Windows 10 (19041+)** — Supported via `EmbedMode::Classic` WorkerW layout (requires verification on a Win10 host).
- **Non-Windows (Linux/macOS CI)** — Core crates (`haemocore`, `ascii-engine`, `renderer`, `settings`, `audio`, `media`, `community`) are cross-platform; `desktop` provides clean no-op stubs outside Windows.

## Graphics APIs
- Primary: `wgpu` selecting **DX12** / **Vulkan** / **DX11** automatically on Windows.
- Fallback: Headless CPU software rasterizer (`renderer::CpuRasterizer`) when no suitable GPU adapter is found or during screenshot/CI capture.

## DPI & Multi-Monitor
- Wallpaper host renders directly in physical screen coordinates (`screen.Bounds` / `VirtualScreen`).
- Supports negative monitor coordinates (monitors left/above primary) via `MapWindowPoints`.
- Handles dynamic resolution, scaling, and monitor hotplug via `DisplaySettingsChanged` debounced rebuilds.

## Known Hardware Verified
- OS: Windows 11 Home Single Language, Build 22631
- CPU: Intel Core i5-11260H @ 2.60 GHz
- GPU: Intel UHD Graphics / NVIDIA GeForce RTX 3050 Laptop GPU
- RAM: 15.7 GB
