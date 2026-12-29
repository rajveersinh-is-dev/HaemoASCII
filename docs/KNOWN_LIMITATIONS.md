# HaemoASCII Known Limitations

1. **Custom HTML/JavaScript wallpapers (WebView2 compatibility):**
   - HaemoASCII is designed to be a pure Rust, browser-free wallpaper engine. Running arbitrary third-party HTML/JS wallpapers from AsciiLive would require embedding Microsoft WebView2 (Chromium). That optional compatibility host is **not** linked into the default binary to preserve low RAM, fast startup, and zero Chromium footprint.
2. **Video import transcoding & MP4 recording:**
   - Static image import (PNG/JPEG/BMP/WebP), procedural photo effects, animated GIF import, and GIF clip export are implemented in pure Rust. Native Windows Media Foundation COM encoding/decoding for arbitrary MP4/MOV/MKV/AVI/WMV streams is not yet implemented in this milestone.
3. **Android companion app:**
   - The Android SDK/NDK and Gradle toolchain are not installed in this build environment. Core crates are kept platform-independent to allow a future Android `NativeActivity`/JNI wrapper without rewriting the engine.
4. **Windows 11 24H2+ and Windows 10 live verification:**
   - Code paths for `Classic`, `Raised`, and `RaisedLayered` `Progman`/`WorkerW` layouts are implemented, but live runtime verification in this environment is performed on Windows 11 Build 22631 (23H2).
5. **Installer format:**
   - Portable Windows ZIP packaging (`scripts/package-portable.ps1`) is provided out of the box. Inno Setup / WiX are not installed in this environment, so `.msi`/`.exe` setup compilation is not executed here.
6. **Weather / GSMTC Media live data:**
   - Weather fetches Open-Meteo only when explicitly enabled and handles offline operation gracefully. Global System Media Transport Controls (GSMTC) live media sessions and full WASAPI loopback audio streaming are modularly structured with safe fallbacks when unavailable.
