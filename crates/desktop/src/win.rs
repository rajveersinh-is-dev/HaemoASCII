#[cfg(windows)]
mod imp {
    use crate::{
        compute_grid_coverage, parse_hotkey, virtual_screen_from_monitors, EmbedMode, MonitorInfo,
        PerfSnapshot, Rect, VisibilityState, COVERAGE_THRESHOLD,
    };
    use haemocore::{MouseState, SystemSnapshot};
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Mutex, OnceLock};
    use std::thread::{self, JoinHandle};
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Foundation::{
        BOOL, ERROR_ALREADY_EXISTS, FILETIME, HWND, LPARAM, POINT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, DeleteObject, EnumDisplayMonitors, GetDC, GetMonitorInfoW, MapWindowPoints,
        ReleaseDC, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
        HMONITOR, MONITORINFOEXW, SRCCOPY,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::{
        CreateMutexW, GetCurrentProcess, GetProcessTimes, GetSystemTimes, SetProcessWorkingSetSize,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, VK_LBUTTON,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW,
        FindWindowW, GetAncestor, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowLongW,
        GetWindowRect, IsIconic, IsWindow, IsWindowVisible, LoadIconW, PeekMessageW, PostMessageW,
        PostQuitMessage, RegisterClassW, SendMessageTimeoutW, SetForegroundWindow, SetParent,
        SetWindowPos, ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage,
        WindowFromPoint, GA_ROOT, GWL_EXSTYLE, HICON, HWND_BOTTOM, HWND_MESSAGE, ICONINFO,
        IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, PM_REMOVE, SMTO_NORMAL, SPIF_SENDCHANGE,
        SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE,
        SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE,
        WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WNDCLASSW, WS_CLIPCHILDREN,
        WS_CLIPSIBLINGS, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
    };

    const WM_SPAWN_WORKER: u32 = 0x052C;
    const SINGLE_INSTANCE_NAME: &str = "HaemoASCII.SingleInstance";
    const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN_VALUE_NAME: &str = "HaemoASCII";

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn win_rect_to_rect(r: RECT) -> Rect {
        Rect::new(r.left, r.top, r.right, r.bottom)
    }

    /// Discovered desktop embedding target.
    #[derive(Debug, Clone)]
    pub struct DesktopEmbedder {
        pub mode: EmbedMode,
        host_hwnd: isize,
        child_hwnd: isize,
    }

    impl DesktopEmbedder {
        /// Discover `Progman` / `WorkerW` and attach `child_hwnd` using the requested `EmbedMode`.
        pub fn attach(
            child_hwnd: isize,
            target_rect: Rect,
            requested: EmbedMode,
        ) -> Result<Self, String> {
            let child = HWND(child_hwnd as *mut _);
            let progman_class = to_wide("Progman");
            // SAFETY: `progman_class` is NUL-terminated UTF-16 and lives for the duration of the call.
            let progman = unsafe { FindWindowW(PCWSTR(progman_class.as_ptr()), PCWSTR::null()) }
                .map_err(|e| format!("Progman not found: {e}"))?;

            // Ask Explorer to spawn a WorkerW behind desktop icons.
            let mut msg_res = 0usize;
            // SAFETY: Sending standard undocumented Progman worker-spawn message with valid HWND.
            let _ = unsafe {
                SendMessageTimeoutW(
                    progman,
                    WM_SPAWN_WORKER,
                    WPARAM(0x0D),
                    LPARAM(0x01),
                    SMTO_NORMAL,
                    1000,
                    Some(&mut msg_res),
                )
            };

            let (host, resolved_mode) = discover_host_hwnd(progman, requested)?;

            if resolved_mode != EmbedMode::Window {
                // SAFETY: `child` and `host` are valid window handles returned by the caller / Win32.
                unsafe {
                    let _ = SetParent(child, Some(host));
                }
                let mut pt = [POINT {
                    x: target_rect.left,
                    y: target_rect.top,
                }];
                // SAFETY: Converting a single stack-allocated POINT from screen to `host` client coords.
                unsafe {
                    let _ = MapWindowPoints(None, Some(host), &mut pt);
                    let _ = SetWindowPos(
                        child,
                        Some(HWND_BOTTOM),
                        pt[0].x,
                        pt[0].y,
                        target_rect.width().max(1),
                        target_rect.height().max(1),
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }

            Ok(Self {
                mode: resolved_mode,
                host_hwnd: host.0 as isize,
                child_hwnd,
            })
        }

        pub fn host_hwnd(&self) -> isize {
            self.host_hwnd
        }

        /// Returns `true` if both the host and embedded wallpaper window remain valid.
        pub fn is_alive(&self) -> bool {
            let host = HWND(self.host_hwnd as *mut _);
            let child = HWND(self.child_hwnd as *mut _);
            // SAFETY: `IsWindow` safely validates any HWND value without dereferencing invalid pointers.
            unsafe { IsWindow(Some(host)).as_bool() && IsWindow(Some(child)).as_bool() }
        }
    }

    fn discover_host_hwnd(
        progman: HWND,
        requested: EmbedMode,
    ) -> Result<(HWND, EmbedMode), String> {
        if requested == EmbedMode::Window {
            return Ok((progman, EmbedMode::Window));
        }

        let defview_cls = to_wide("SHELLDLL_DefView");
        let workerw_cls = to_wide("WorkerW");

        // Win11 24H2+ Raised layout: `SHELLDLL_DefView` is a direct child of `Progman`.
        // SAFETY: `defview_cls` and `workerw_cls` are NUL-terminated UTF-16 buffers.
        let progman_defview = unsafe {
            FindWindowExW(
                Some(progman),
                None,
                PCWSTR(defview_cls.as_ptr()),
                PCWSTR::null(),
            )
        }
        .ok();
        let progman_workerw = unsafe {
            FindWindowExW(
                Some(progman),
                None,
                PCWSTR(workerw_cls.as_ptr()),
                PCWSTR::null(),
            )
        }
        .ok();

        if matches!(
            requested,
            EmbedMode::Auto | EmbedMode::Raised | EmbedMode::RaisedLayered
        ) && progman_defview.is_some()
        {
            if let Some(w) = progman_workerw {
                let mode = if requested == EmbedMode::RaisedLayered {
                    EmbedMode::RaisedLayered
                } else {
                    EmbedMode::Raised
                };
                return Ok((w, mode));
            }
            if requested == EmbedMode::Raised || requested == EmbedMode::RaisedLayered {
                return Ok((progman, requested));
            }
        }

        // Classic Win10 / Win11 23H2 layout: find top-level WorkerW sibling after the one holding SHELLDLL_DefView.
        struct FindWorkerCtx {
            defview_cls: Vec<u16>,
            workerw_cls: Vec<u16>,
            found: Option<HWND>,
        }
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: `lparam` points to stack-allocated `FindWorkerCtx` for the duration of `EnumWindows`.
            let ctx = unsafe { &mut *(lparam.0 as *mut FindWorkerCtx) };
            let defview = unsafe {
                FindWindowExW(
                    Some(hwnd),
                    None,
                    PCWSTR(ctx.defview_cls.as_ptr()),
                    PCWSTR::null(),
                )
            };
            if defview.is_ok() {
                if let Ok(sibling) = unsafe {
                    FindWindowExW(
                        None,
                        Some(hwnd),
                        PCWSTR(ctx.workerw_cls.as_ptr()),
                        PCWSTR::null(),
                    )
                } {
                    ctx.found = Some(sibling);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }

        let mut ctx = FindWorkerCtx {
            defview_cls,
            workerw_cls,
            found: None,
        };
        // SAFETY: `ctx` lives on the stack for the entire synchronous `EnumWindows` call.
        let _ = unsafe { EnumWindows(Some(enum_proc), LPARAM(&mut ctx as *mut _ as isize)) };

        if let Some(w) = ctx.found {
            Ok((w, EmbedMode::Classic))
        } else {
            Ok((progman, EmbedMode::Classic))
        }
    }

    /// Ask Windows to repaint the system wallpaper (`SPI_SETDESKWALLPAPER`).
    pub fn refresh_system_wallpaper() {
        // SAFETY: Passing NULL requests a wallpaper refresh with no string buffer read.
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_SETDESKWALLPAPER,
                0,
                None,
                SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
            );
        }
    }

    /// Enumerate all connected display monitors.
    pub fn enumerate_monitors() -> Vec<MonitorInfo> {
        unsafe extern "system" fn cb(
            hmon: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            // SAFETY: `lparam` points to `Vec<MonitorInfo>` alive for the synchronous call.
            let out = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            // SAFETY: `cbSize` is initialized and `info` is valid writable memory.
            if unsafe { GetMonitorInfoW(hmon, &mut info.monitorInfo as *mut _ as *mut _) }.as_bool()
            {
                let len = info
                    .szDevice
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szDevice.len());
                let id = String::from_utf16_lossy(&info.szDevice[..len]);
                out.push(MonitorInfo {
                    id,
                    bounds: win_rect_to_rect(info.monitorInfo.rcMonitor),
                    work_area: win_rect_to_rect(info.monitorInfo.rcWork),
                    primary: (info.monitorInfo.dwFlags & 1) != 0,
                    dpi: 96,
                });
            }
            BOOL(1)
        }

        let mut monitors: Vec<MonitorInfo> = Vec::new();
        // SAFETY: `monitors` stays alive on the stack throughout `EnumDisplayMonitors`.
        let _ = unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(cb),
                LPARAM(&mut monitors as *mut _ as isize),
            )
        };
        monitors
    }

    /// Return the virtual screen bounds spanning all monitors (supports negative coords).
    pub fn virtual_screen() -> Rect {
        virtual_screen_from_monitors(&enumerate_monitors())
    }

    /// Polls battery, fullscreen, and 32x18 covered-desktop state.
    #[derive(Debug, Default)]
    pub struct VisibilityWatcher;

    impl VisibilityWatcher {
        pub fn new() -> Self {
            Self
        }

        pub fn check(&self, monitor: Rect, self_hwnd: isize) -> VisibilityState {
            let mut power = SYSTEM_POWER_STATUS::default();
            // SAFETY: `power` is valid writable stack memory.
            let on_battery =
                unsafe { GetSystemPowerStatus(&mut power) }.is_ok() && power.ACLineStatus == 0;

            let mut fullscreen = false;
            // SAFETY: `GetForegroundWindow` has no preconditions.
            let fg = unsafe { GetForegroundWindow() };
            if !fg.0.is_null() && fg.0 as isize != self_hwnd {
                if let Some(r) = visible_window_rect(fg) {
                    fullscreen = r.covers(monitor);
                }
            }

            struct EnumCtx {
                self_hwnd: isize,
                monitor: Rect,
                rects: Vec<Rect>,
            }
            unsafe extern "system" fn collect_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
                // SAFETY: `lparam` points to stack-allocated `EnumCtx` during synchronous `EnumWindows`.
                let ctx = unsafe { &mut *(lparam.0 as *mut EnumCtx) };
                if hwnd.0 as isize == ctx.self_hwnd {
                    return BOOL(1);
                }
                if let Some(r) = visible_window_rect(hwnd) {
                    if r.right > ctx.monitor.left
                        && r.left < ctx.monitor.right
                        && r.bottom > ctx.monitor.top
                        && r.top < ctx.monitor.bottom
                    {
                        ctx.rects.push(r);
                    }
                }
                BOOL(1)
            }

            let mut ctx = EnumCtx {
                self_hwnd,
                monitor,
                rects: Vec::new(),
            };
            // SAFETY: `ctx` outlives `EnumWindows`.
            let _ = unsafe { EnumWindows(Some(collect_cb), LPARAM(&mut ctx as *mut _ as isize)) };

            let coverage_ratio = compute_grid_coverage(monitor, &ctx.rects);
            VisibilityState {
                on_battery,
                fullscreen,
                covered: coverage_ratio >= COVERAGE_THRESHOLD,
                coverage_ratio,
            }
        }
    }

    fn visible_window_rect(hwnd: HWND) -> Option<Rect> {
        // SAFETY: Querying standard window visibility/style attributes on an enumerated HWND.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                return None;
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0) != 0 {
                return None;
            }
            let mut cloaked: u32 = 0;
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED,
                &mut cloaked as *mut _ as *mut _,
                std::mem::size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return None;
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut r as *mut _ as *mut _,
                std::mem::size_of::<RECT>() as u32,
            )
            .is_err()
                && GetWindowRect(hwnd, &mut r).is_err()
            {
                return None;
            }
            let rect = win_rect_to_rect(r);
            if rect.is_empty() {
                None
            } else {
                Some(rect)
            }
        }
    }

    /// Zero-hook cursor tracker polling `GetCursorPos`, `WindowFromPoint`, `GetAncestor`, and `GetAsyncKeyState`.
    #[derive(Debug, Default)]
    pub struct MouseTracker {
        was_down: bool,
        click_pulse: f32,
    }

    impl MouseTracker {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn poll(&mut self, target: Rect, desktop_hwnd: isize, dt_sec: f32) -> MouseState {
            let mut pt = POINT::default();
            // SAFETY: `pt` is valid writable stack memory.
            let ok = unsafe { GetCursorPos(&mut pt) }.is_ok();
            let inside = if ok && target.contains(pt.x, pt.y) {
                if desktop_hwnd == 0 {
                    true
                } else {
                    // SAFETY: Querying root window under current cursor position.
                    let hit = unsafe { WindowFromPoint(pt) };
                    let root = unsafe { GetAncestor(hit, GA_ROOT) };
                    root.0 as isize == desktop_hwnd || hit.0 as isize == desktop_hwnd
                }
            } else {
                false
            };

            // SAFETY: `GetAsyncKeyState` reads key state without installing any hook.
            let down = (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;
            if down && !self.was_down && inside {
                self.click_pulse = 1.0;
            } else {
                self.click_pulse = (self.click_pulse - dt_sec * 3.0).max(0.0);
            }
            self.was_down = down;

            let x = if target.width() > 0 {
                ((pt.x - target.left) as f32 / target.width() as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let y = if target.height() > 0 {
                ((pt.y - target.top) as f32 / target.height() as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };

            MouseState {
                x,
                y,
                inside,
                down: down && inside,
                click_pulse: self.click_pulse,
            }
        }
    }

    /// Real CPU/RAM/battery sampler using `GetSystemTimes`, `GlobalMemoryStatusEx`, and `GetSystemPowerStatus`.
    #[derive(Debug, Default)]
    pub struct SystemStats {
        prev_idle: u64,
        prev_kernel: u64,
        prev_user: u64,
        initialized: bool,
    }

    impl SystemStats {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn sample(&mut self) -> SystemSnapshot {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            let mut cpu_pct = 0.0f32;

            // SAFETY: Output pointers refer to valid stack-allocated `FILETIME` structs.
            if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
                .is_ok()
            {
                let i = filetime_to_u64(idle);
                let k = filetime_to_u64(kernel);
                let u = filetime_to_u64(user);
                if self.initialized {
                    let di = i.saturating_sub(self.prev_idle);
                    let dt = k.saturating_sub(self.prev_kernel) + u.saturating_sub(self.prev_user);
                    if dt > 0 {
                        cpu_pct = ((dt.saturating_sub(di)) as f64 / dt as f64 * 100.0) as f32;
                    }
                }
                self.prev_idle = i;
                self.prev_kernel = k;
                self.prev_user = u;
                self.initialized = true;
            }

            let mut mem = MEMORYSTATUSEX::default();
            mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            let (ram_pct, ram_used_gb, ram_total_gb) =
                // SAFETY: `mem.dwLength` is set to the struct size before calling.
                if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
                    let total = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
                    let avail = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
                    let used = (total - avail).max(0.0);
                    (mem.dwMemoryLoad as f32, used as f32, total as f32)
                } else {
                    (0.0, 0.0, 0.0)
                };

            let mut power = SYSTEM_POWER_STATUS::default();
            // SAFETY: `power` is valid stack memory.
            let (battery_pct, charging, on_battery) =
                if unsafe { GetSystemPowerStatus(&mut power) }.is_ok() {
                    let pct = if power.BatteryLifePercent <= 100 {
                        power.BatteryLifePercent as f32
                    } else {
                        100.0
                    };
                    (pct, (power.BatteryFlag & 8) != 0, power.ACLineStatus == 0)
                } else {
                    (100.0, false, false)
                };

            SystemSnapshot {
                cpu_pct: cpu_pct.clamp(0.0, 100.0),
                ram_pct: ram_pct.clamp(0.0, 100.0),
                ram_used_gb,
                ram_total_gb,
                disk_pct: 0.0,
                battery_pct,
                charging,
                on_battery,
            }
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCountersEx {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }

    /// Current-process CPU and memory monitor.
    #[derive(Debug, Default)]
    pub struct PerfMonitor {
        prev_proc: u64,
        prev_sys: u64,
        initialized: bool,
    }

    impl PerfMonitor {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn sample(&mut self) -> PerfSnapshot {
            let mut cpu_pct = 0.0f32;
            let mut create = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut pkernel = FILETIME::default();
            let mut puser = FILETIME::default();
            let mut sidle = FILETIME::default();
            let mut skernel = FILETIME::default();
            let mut suser = FILETIME::default();

            // SAFETY: Calling `GetProcessTimes` and `GetSystemTimes` with valid stack outputs.
            let ok_proc = unsafe {
                GetProcessTimes(
                    GetCurrentProcess(),
                    &mut create,
                    &mut exit,
                    &mut pkernel,
                    &mut puser,
                )
            }
            .is_ok();
            let ok_sys =
                unsafe { GetSystemTimes(Some(&mut sidle), Some(&mut skernel), Some(&mut suser)) }
                    .is_ok();
            if ok_proc && ok_sys {
                let proc_t = filetime_to_u64(pkernel) + filetime_to_u64(puser);
                let sys_t = filetime_to_u64(skernel) + filetime_to_u64(suser);
                if self.initialized {
                    let dp = proc_t.saturating_sub(self.prev_proc);
                    let ds = sys_t.saturating_sub(self.prev_sys);
                    if ds > 0 {
                        cpu_pct = (dp as f64 / ds as f64 * 100.0) as f32;
                    }
                }
                self.prev_proc = proc_t;
                self.prev_sys = sys_t;
                self.initialized = true;
            }

            let mut working_set_mb = 0.0f32;
            let mut private_mb = 0.0f32;
            let k32_name = to_wide("kernel32.dll");
            // SAFETY: Dynamically resolving `K32GetProcessMemoryInfo` from always-loaded kernel32.dll.
            if let Ok(hmod) = unsafe { GetModuleHandleW(PCWSTR(k32_name.as_ptr())) } {
                if let Some(sym) =
                    unsafe { GetProcAddress(hmod, windows::core::s!("K32GetProcessMemoryInfo")) }
                {
                    type FnMem = unsafe extern "system" fn(
                        windows::Win32::Foundation::HANDLE,
                        *mut ProcessMemoryCountersEx,
                        u32,
                    ) -> BOOL;
                    let func: FnMem = unsafe { std::mem::transmute(sym) };
                    let mut pmc = ProcessMemoryCountersEx {
                        cb: std::mem::size_of::<ProcessMemoryCountersEx>() as u32,
                        ..Default::default()
                    };
                    if unsafe { func(GetCurrentProcess(), &mut pmc, pmc.cb) }.as_bool() {
                        working_set_mb = pmc.working_set_size as f32 / (1024.0 * 1024.0);
                        private_mb = pmc.private_usage as f32 / (1024.0 * 1024.0);
                    }
                }
            }

            PerfSnapshot {
                cpu_pct: cpu_pct.clamp(0.0, 100.0),
                working_set_mb,
                private_mb,
            }
        }
    }

    /// Named-mutex single-instance guard (`HaemoASCII.SingleInstance`).
    pub struct SingleInstance {
        handle: windows::Win32::Foundation::HANDLE,
        already_running: bool,
    }

    impl SingleInstance {
        pub fn acquire() -> Self {
            let name = to_wide(SINGLE_INSTANCE_NAME);
            // SAFETY: `name` is NUL-terminated UTF-16. Handle is closed on `Drop`.
            match unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) } {
                Ok(h) => {
                    let already = unsafe { windows::Win32::Foundation::GetLastError() }
                        == ERROR_ALREADY_EXISTS;
                    Self {
                        handle: h,
                        already_running: already,
                    }
                }
                Err(_) => Self {
                    handle: windows::Win32::Foundation::HANDLE(std::ptr::null_mut()),
                    already_running: false,
                },
            }
        }

        pub fn is_already_running(&self) -> bool {
            self.already_running
        }
    }

    impl Drop for SingleInstance {
        fn drop(&mut self) {
            if !self.handle.0.is_null() {
                // SAFETY: `self.handle` was returned by `CreateMutexW` and is closed exactly once.
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
            }
        }
    }

    /// Read/write `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\HaemoASCII`.
    pub struct Autostart;

    impl Autostart {
        pub fn is_enabled() -> bool {
            let key_path = to_wide(RUN_KEY_PATH);
            let val_name = to_wide(RUN_VALUE_NAME);
            let mut hkey = HKEY::default();
            // SAFETY: Reading an HKCU Run key value with valid NUL-terminated UTF-16 names.
            if unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key_path.as_ptr()),
                    None,
                    KEY_READ,
                    &mut hkey,
                )
            }
            .is_err()
            {
                return false;
            }
            let mut buf = [0u16; 512];
            let mut size = (buf.len() * 2) as u32;
            let ok = unsafe {
                RegQueryValueExW(
                    hkey,
                    PCWSTR(val_name.as_ptr()),
                    None,
                    None,
                    Some(buf.as_mut_ptr() as *mut u8),
                    Some(&mut size),
                )
            }
            .is_ok();
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            ok && size > 2
        }

        pub fn set_enabled(enabled: bool, exe_path: &str) -> Result<(), String> {
            let key_path = to_wide(RUN_KEY_PATH);
            let val_name = to_wide(RUN_VALUE_NAME);
            let mut hkey = HKEY::default();
            // SAFETY: Opening HKCU Run key for write access; closed before returning.
            let status = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key_path.as_ptr()),
                    None,
                    KEY_WRITE,
                    &mut hkey,
                )
            };
            if status.is_err() {
                return Err(format!("Failed to open HKCU Run key: {:?}", status));
            }
            let res = if enabled {
                let cmd = format!("\"{exe_path}\" --tray");
                let wide = to_wide(&cmd);
                let bytes = unsafe {
                    std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2)
                };
                unsafe {
                    RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), None, REG_SZ, Some(bytes))
                }
            } else {
                unsafe { RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr())) }
            };
            unsafe {
                let _ = RegCloseKey(hkey);
            }
            if res.is_err() && enabled {
                Err(format!("Failed to update autostart value: {:?}", res))
            } else {
                Ok(())
            }
        }
    }

    /// Global hotkey registration manager using `RegisterHotKey` with `MOD_NOREPEAT`.
    #[derive(Debug, Default)]
    pub struct HotkeyManager {
        hwnd: isize,
        registered_ids: Vec<i32>,
    }

    impl HotkeyManager {
        pub fn new(hwnd: isize) -> Self {
            Self {
                hwnd,
                registered_ids: Vec::new(),
            }
        }

        pub fn register(&mut self, id: i32, spec_str: &str) -> Result<(), String> {
            let spec = parse_hotkey(spec_str)
                .ok_or_else(|| format!("Invalid hotkey specification: '{spec_str}'"))?;
            let hwnd = if self.hwnd != 0 {
                Some(HWND(self.hwnd as *mut _))
            } else {
                None
            };
            // SAFETY: Calling `RegisterHotKey` with parsed modifier flags and virtual key code.
            unsafe { RegisterHotKey(hwnd, id, HOT_KEY_MODIFIERS(spec.modifiers), spec.vk) }
                .map_err(|e| format!("RegisterHotKey('{spec_str}') failed: {e}"))?;
            self.registered_ids.push(id);
            Ok(())
        }

        pub fn unregister_all(&mut self) {
            let hwnd = if self.hwnd != 0 {
                Some(HWND(self.hwnd as *mut _))
            } else {
                None
            };
            for id in self.registered_ids.drain(..) {
                // SAFETY: Unregistering IDs previously registered on the same HWND.
                unsafe {
                    let _ = UnregisterHotKey(hwnd, id);
                }
            }
        }
    }

    impl Drop for HotkeyManager {
        fn drop(&mut self) {
            self.unregister_all();
        }
    }

    /// Enable or disable immersive dark mode title bar on Windows 10/11.
    pub fn set_dwm_dark_titlebar(hwnd: isize, dark: bool) {
        let value: BOOL = BOOL(if dark { 1 } else { 0 });
        // SAFETY: Passing a valid stack-allocated BOOL of exact size to `DwmSetWindowAttribute`.
        unsafe {
            let _ = DwmSetWindowAttribute(
                HWND(hwnd as *mut _),
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &value as *const _ as *const _,
                std::mem::size_of::<BOOL>() as u32,
            );
        }
    }

    #[allow(dead_code)]
    fn _unused_pwstr(_: PWSTR) {}

    unsafe extern "system" fn desktop_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY: Delegates standard Win32 message handling to `DefWindowProcW`.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Borderless Win32 desktop wallpaper surface embedded behind desktop icons via
    /// [`DesktopEmbedder`] and updated via zero-alloc BGRA `StretchDIBits`.
    pub struct DesktopCanvasWindow {
        hwnd: HWND,
        rect: Rect,
        embedder: DesktopEmbedder,
        bgra_buf: Vec<u8>,
    }

    impl DesktopCanvasWindow {
        pub fn create(target_rect: Rect, requested_mode: EmbedMode) -> Result<Self, String> {
            let class_name = to_wide("HaemoASCIIDesktopHost");
            let title = to_wide("HaemoASCII Desktop");
            // SAFETY: `GetModuleHandleW(None)` retrieves current exe HINSTANCE.
            // `RegisterClassW` may fail if already registered, which is harmless.
            let hinst = unsafe { GetModuleHandleW(None) }
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let wc = WNDCLASSW {
                lpfnWndProc: Some(desktop_wndproc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            // SAFETY: `wc` contains valid pointers for the duration of the call.
            unsafe {
                let _ = RegisterClassW(&wc);
            }

            // Create off-screen first to avoid any visual flash before embedding.
            // SAFETY: Class is registered above, pointers are valid NUL-terminated UTF-16.
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    PCWSTR(class_name.as_ptr()),
                    PCWSTR(title.as_ptr()),
                    WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                    -32000,
                    -32000,
                    target_rect.width().max(1),
                    target_rect.height().max(1),
                    None,
                    None,
                    Some(hinst.into()),
                    None,
                )
            }
            .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

            let embedder =
                match DesktopEmbedder::attach(hwnd.0 as isize, target_rect, requested_mode) {
                    Ok(e) => e,
                    Err(err) => {
                        // SAFETY: Destroying the valid HWND we just created.
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                        return Err(err);
                    }
                };

            Ok(Self {
                hwnd,
                rect: target_rect,
                embedder,
                bgra_buf: Vec::new(),
            })
        }

        pub fn hwnd(&self) -> isize {
            self.hwnd.0 as isize
        }

        pub fn mode(&self) -> EmbedMode {
            self.embedder.mode
        }

        pub fn is_alive(&self) -> bool {
            self.embedder.is_alive()
        }

        /// Pump pending Win32 messages without blocking.
        pub fn pump_messages(&self) {
            let mut msg = MSG::default();
            // SAFETY: `msg` is valid stack memory; drains queued messages for this thread.
            unsafe {
                while PeekMessageW(&mut msg, Some(self.hwnd), 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        /// Blit an RGBA frame onto the embedded desktop window using a reused BGRA buffer.
        pub fn present_rgba(&mut self, rgba: &[u8], width: u32, height: u32) {
            let expected = (width as usize)
                .saturating_mul(height as usize)
                .saturating_mul(4);
            if width == 0 || height == 0 || rgba.len() < expected {
                return;
            }
            self.bgra_buf.resize(expected, 255);
            for (dst, src) in self
                .bgra_buf
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(rgba[..expected].as_chunks::<4>().0.iter())
            {
                dst[0] = src[2]; // B
                dst[1] = src[1]; // G
                dst[2] = src[0]; // R
                dst[3] = 255; // A
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32), // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let dst_w = self.rect.width().max(1);
            let dst_h = self.rect.height().max(1);

            // SAFETY: Valid window DC paired with `ReleaseDC`; `bmi` and `bgra_buf` are valid
            // and match `width` x `height` x 4 bytes for the duration of `StretchDIBits`.
            unsafe {
                let hdc = GetDC(Some(self.hwnd));
                if !hdc.is_invalid() {
                    let _ = StretchDIBits(
                        hdc,
                        0,
                        0,
                        dst_w,
                        dst_h,
                        0,
                        0,
                        width as i32,
                        height as i32,
                        Some(self.bgra_buf.as_ptr() as *const _),
                        &bmi,
                        DIB_RGB_COLORS,
                        SRCCOPY,
                    );
                    let _ = ReleaseDC(Some(self.hwnd), hdc);
                }
            }
        }
    }

    impl Drop for DesktopCanvasWindow {
        fn drop(&mut self) {
            // SAFETY: Destroys our owned window handle and refreshes the system wallpaper.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            refresh_system_wallpaper();
        }
    }

    fn create_brand_hicon(size: u32) -> Option<HICON> {
        let rgba = haemocore::app_icon_rgba(size);
        let mut bgra = vec![0u8; rgba.len()];
        for (dst, src) in bgra
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(rgba.as_chunks::<4>().0.iter())
        {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }
        let mask = vec![0u8; ((size * size) / 8) as usize];
        // SAFETY: `bgra` and `mask` match `size x size` bitmaps; temporary GDI bitmaps are
        // deleted immediately after `CreateIconIndirect` copies them.
        unsafe {
            let color_bmp = CreateBitmap(
                size as i32,
                size as i32,
                1,
                32,
                Some(bgra.as_ptr() as *const _),
            );
            if color_bmp.is_invalid() {
                return None;
            }
            let mask_bmp = CreateBitmap(
                size as i32,
                size as i32,
                1,
                1,
                Some(mask.as_ptr() as *const _),
            );
            if mask_bmp.is_invalid() {
                let _ = DeleteObject(color_bmp.into());
                return None;
            }
            let info = ICONINFO {
                fIcon: BOOL(1),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask_bmp,
                hbmColor: color_bmp,
            };
            let icon = CreateIconIndirect(&info).ok();
            let _ = DeleteObject(color_bmp.into());
            let _ = DeleteObject(mask_bmp.into());
            icon
        }
    }

    const WM_TRAY_ICON: u32 = WM_APP + 17;
    const TRAY_ICON_ID: u32 = 1;
    const MENU_OPEN: usize = 1001;
    const MENU_PAUSE: usize = 1002;
    const MENU_NEXT: usize = 1003;
    const MENU_EXIT: usize = 1004;

    /// Ask Windows to trim unused pages from this process's working set.
    pub fn trim_working_set() {
        // SAFETY: Passing `usize::MAX, usize::MAX` is the documented Win32 sentinel to trim
        // the current process's working set safely without restricting future allocations.
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    /// Find an existing window by exact title (even if hidden in tray), show it, and focus it.
    pub fn find_and_focus_window(title: &str) -> bool {
        let title_w = to_wide(title);
        // SAFETY: `title_w` is NUL-terminated UTF-16; checks non-zero HWND before focusing.
        let hwnd = unsafe { FindWindowW(None, PCWSTR(title_w.as_ptr())) }.ok();
        if let Some(h) = hwnd {
            if !h.0.is_null() {
                show_and_focus_window(h.0 as isize);
                return true;
            }
        }
        false
    }

    /// Show, restore, and bring a top-level window handle to the foreground directly via Win32.
    pub fn show_and_focus_window(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        let h = HWND(hwnd as *mut _);
        // SAFETY: Checks `IsWindow` before invoking `ShowWindow` / `SetForegroundWindow`.
        unsafe {
            if IsWindow(Some(h)).as_bool() {
                let _ = ShowWindow(h, SW_SHOW);
                let _ = ShowWindow(h, SW_RESTORE);
                let _ = SetForegroundWindow(h);
            }
        }
    }

    type TrayCallback = Box<dyn Fn(crate::TrayAction) + Send + Sync + 'static>;
    static TRAY_TX: OnceLock<Mutex<Option<Sender<crate::TrayAction>>>> = OnceLock::new();
    static TRAY_CB: OnceLock<Mutex<Option<TrayCallback>>> = OnceLock::new();

    fn send_tray_action(action: crate::TrayAction) {
        if let Some(m) = TRAY_CB.get() {
            if let Ok(guard) = m.lock() {
                if let Some(cb) = guard.as_ref() {
                    cb(action);
                }
            }
        }
        if let Some(m) = TRAY_TX.get() {
            if let Ok(guard) = m.lock() {
                if let Some(tx) = guard.as_ref() {
                    let _ = tx.send(action);
                }
            }
        }
    }

    unsafe extern "system" fn tray_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        match msg {
            WM_TRAY_ICON => {
                let evt = (lparam.0 as u32) & 0xFFFF;
                match evt {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        send_tray_action(crate::TrayAction::OpenGallery);
                    }
                    WM_RBUTTONUP => {
                        // SAFETY: Creating a transient Win32 popup menu tied to `hwnd`.
                        unsafe {
                            if let Ok(menu) = CreatePopupMenu() {
                                let open_lbl = to_wide("Open HaemoASCII");
                                let pause_lbl = to_wide("Pause / Resume");
                                let next_lbl = to_wide("Next Wallpaper");
                                let exit_lbl = to_wide("Exit");
                                let _ = AppendMenuW(
                                    menu,
                                    MF_STRING,
                                    MENU_OPEN,
                                    PCWSTR(open_lbl.as_ptr()),
                                );
                                let _ = AppendMenuW(
                                    menu,
                                    MF_STRING,
                                    MENU_PAUSE,
                                    PCWSTR(pause_lbl.as_ptr()),
                                );
                                let _ = AppendMenuW(
                                    menu,
                                    MF_STRING,
                                    MENU_NEXT,
                                    PCWSTR(next_lbl.as_ptr()),
                                );
                                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                                let _ = AppendMenuW(
                                    menu,
                                    MF_STRING,
                                    MENU_EXIT,
                                    PCWSTR(exit_lbl.as_ptr()),
                                );

                                let mut pt = POINT::default();
                                let _ = GetCursorPos(&mut pt);
                                // Required by Win32 so menu dismisses when clicking elsewhere.
                                let _ = SetForegroundWindow(hwnd);
                                let cmd = TrackPopupMenu(
                                    menu,
                                    TPM_RETURNCMD
                                        | TPM_RIGHTBUTTON
                                        | TPM_BOTTOMALIGN
                                        | TPM_LEFTALIGN,
                                    pt.x,
                                    pt.y,
                                    Some(0),
                                    hwnd,
                                    None,
                                );
                                let _ = DestroyMenu(menu);

                                match cmd.0 as usize {
                                    MENU_OPEN => send_tray_action(crate::TrayAction::OpenGallery),
                                    MENU_PAUSE => send_tray_action(crate::TrayAction::TogglePause),
                                    MENU_NEXT => send_tray_action(crate::TrayAction::NextWallpaper),
                                    MENU_EXIT => send_tray_action(crate::TrayAction::Exit),
                                    _ => {}
                                }
                            }
                        }
                    }
                    _ => {}
                }
                windows::Win32::Foundation::LRESULT(0)
            }
            WM_CLOSE => {
                // SAFETY: Valid window handle owned by tray thread.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                windows::Win32::Foundation::LRESULT(0)
            }
            WM_DESTROY => {
                // SAFETY: Ends message loop on tray thread only.
                unsafe {
                    PostQuitMessage(0);
                }
                windows::Win32::Foundation::LRESULT(0)
            }
            _ => {
                // SAFETY: Delegates remaining messages to Win32 default handler.
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
    }

    /// Native Win32 notification-area (system tray) icon running on a lightweight
    /// message-only window thread.
    pub struct SystemTray {
        rx: Receiver<crate::TrayAction>,
        hwnd: isize,
        join: Option<JoinHandle<()>>,
    }

    impl SystemTray {
        /// Spawn the tray icon with a direct callback invoked on the tray thread itself.
        /// This guarantees tray buttons work instantly even when the main GUI window is hidden.
        pub fn spawn_with_callback<F>(tooltip: &str, callback: F) -> Result<Self, String>
        where
            F: Fn(crate::TrayAction) + Send + Sync + 'static,
        {
            let cb_slot = TRAY_CB.get_or_init(|| Mutex::new(None));
            if let Ok(mut guard) = cb_slot.lock() {
                *guard = Some(Box::new(callback));
            }
            Self::spawn(tooltip)
        }

        pub fn spawn(tooltip: &str) -> Result<Self, String> {
            let (tx, rx) = mpsc::channel();
            let slot = TRAY_TX.get_or_init(|| Mutex::new(None));
            if let Ok(mut guard) = slot.lock() {
                *guard = Some(tx);
            }

            let (hwnd_tx, hwnd_rx) = mpsc::channel::<Result<isize, String>>();
            let tip = tooltip.to_string();

            let join = thread::spawn(move || {
                let class_name = to_wide("HaemoASCIITrayHost");
                let title = to_wide("HaemoASCII Tray");
                // SAFETY: Current module handle and valid static window class fields.
                let hinst = match unsafe { GetModuleHandleW(None) } {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = hwnd_tx.send(Err(format!("GetModuleHandleW failed: {e}")));
                        return;
                    }
                };
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(tray_wndproc),
                    hInstance: hinst.into(),
                    lpszClassName: PCWSTR(class_name.as_ptr()),
                    ..Default::default()
                };
                // SAFETY: `wc` pointers stay valid for `RegisterClassW`.
                unsafe {
                    let _ = RegisterClassW(&wc);
                }

                // SAFETY: Creates a message-only window (`HWND_MESSAGE`) owned by this thread.
                let hwnd = match unsafe {
                    CreateWindowExW(
                        WS_EX_TOOLWINDOW,
                        PCWSTR(class_name.as_ptr()),
                        PCWSTR(title.as_ptr()),
                        WS_POPUP,
                        0,
                        0,
                        0,
                        0,
                        Some(HWND_MESSAGE),
                        None,
                        Some(hinst.into()),
                        None,
                    )
                } {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = hwnd_tx.send(Err(format!("Tray CreateWindowExW failed: {e}")));
                        return;
                    }
                };

                let custom_icon = create_brand_hicon(32);
                let mut nid = NOTIFYICONDATAW {
                    cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: TRAY_ICON_ID,
                    uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    uCallbackMessage: WM_TRAY_ICON,
                    // SAFETY: Uses custom ARGB brand HICON, falling back to `IDI_APPLICATION`.
                    hIcon: custom_icon.unwrap_or_else(|| {
                        unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default()
                    }),
                    ..Default::default()
                };
                let tip_u16 = to_wide(&tip);
                let copy_len = tip_u16.len().min(nid.szTip.len().saturating_sub(1));
                nid.szTip[..copy_len].copy_from_slice(&tip_u16[..copy_len]);

                // SAFETY: `nid` is fully initialized with valid `hWnd` and `cbSize`.
                let added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.as_bool();
                if !added {
                    // SAFETY: Cleanup owned window and custom HICON on failure.
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                        if let Some(ic) = custom_icon {
                            let _ = DestroyIcon(ic);
                        }
                    }
                    let _ = hwnd_tx.send(Err("Shell_NotifyIconW(NIM_ADD) failed".into()));
                    return;
                }

                let _ = hwnd_tx.send(Ok(hwnd.0 as isize));

                let mut msg = MSG::default();
                // SAFETY: Standard Win32 message pump for this thread's message-only window.
                unsafe {
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
                    if let Some(ic) = custom_icon {
                        let _ = DestroyIcon(ic);
                    }
                }
            });

            let hwnd = hwnd_rx
                .recv()
                .map_err(|_| "Tray thread exited unexpectedly".to_string())??;
            Ok(Self {
                rx,
                hwnd,
                join: Some(join),
            })
        }

        /// Drain the next pending tray action, if any.
        pub fn try_recv(&self) -> Option<crate::TrayAction> {
            self.rx.try_recv().ok()
        }
    }

    impl Drop for SystemTray {
        fn drop(&mut self) {
            if let Some(m) = TRAY_CB.get() {
                if let Ok(mut guard) = m.lock() {
                    *guard = None;
                }
            }
            if let Some(m) = TRAY_TX.get() {
                if let Ok(mut guard) = m.lock() {
                    *guard = None;
                }
            }
            if self.hwnd != 0 {
                // SAFETY: Posts `WM_CLOSE` to our owned tray thread window.
                unsafe {
                    let _ = PostMessageW(
                        Some(HWND(self.hwnd as *mut _)),
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{EmbedMode, MonitorInfo, PerfSnapshot, Rect, VisibilityState};
    use haemocore::{MouseState, SystemSnapshot};

    #[derive(Debug, Clone)]
    pub struct DesktopEmbedder {
        pub mode: EmbedMode,
    }

    impl DesktopEmbedder {
        pub fn attach(
            _child_hwnd: isize,
            _target_rect: Rect,
            _requested: EmbedMode,
        ) -> Result<Self, String> {
            Err("Desktop embedding is only supported on Windows".into())
        }

        pub fn host_hwnd(&self) -> isize {
            0
        }

        pub fn is_alive(&self) -> bool {
            false
        }
    }

    pub fn refresh_system_wallpaper() {}

    pub fn enumerate_monitors() -> Vec<MonitorInfo> {
        vec![MonitorInfo {
            id: "PRIMARY".into(),
            bounds: Rect::new(0, 0, 1920, 1080),
            work_area: Rect::new(0, 0, 1920, 1040),
            primary: true,
            dpi: 96,
        }]
    }

    pub fn virtual_screen() -> Rect {
        Rect::new(0, 0, 1920, 1080)
    }

    #[derive(Debug, Default)]
    pub struct VisibilityWatcher;

    impl VisibilityWatcher {
        pub fn new() -> Self {
            Self
        }

        pub fn check(&self, _monitor: Rect, _self_hwnd: isize) -> VisibilityState {
            VisibilityState::default()
        }
    }

    #[derive(Debug, Default)]
    pub struct MouseTracker;

    impl MouseTracker {
        pub fn new() -> Self {
            Self
        }

        pub fn poll(&mut self, _target: Rect, _desktop_hwnd: isize, _dt_sec: f32) -> MouseState {
            MouseState::default()
        }
    }

    #[derive(Debug, Default)]
    pub struct SystemStats;

    impl SystemStats {
        pub fn new() -> Self {
            Self
        }

        pub fn sample(&mut self) -> SystemSnapshot {
            SystemSnapshot::default()
        }
    }

    #[derive(Debug, Default)]
    pub struct PerfMonitor;

    impl PerfMonitor {
        pub fn new() -> Self {
            Self
        }

        pub fn sample(&mut self) -> PerfSnapshot {
            PerfSnapshot::default()
        }
    }

    pub struct SingleInstance;

    impl SingleInstance {
        pub fn acquire() -> Self {
            Self
        }

        pub fn is_already_running(&self) -> bool {
            false
        }
    }

    pub struct Autostart;

    impl Autostart {
        pub fn is_enabled() -> bool {
            false
        }

        pub fn set_enabled(_enabled: bool, _exe_path: &str) -> Result<(), String> {
            Err("Autostart registry is only supported on Windows".into())
        }
    }

    #[derive(Debug, Default)]
    pub struct HotkeyManager;

    impl HotkeyManager {
        pub fn new(_hwnd: isize) -> Self {
            Self
        }

        pub fn register(&mut self, _id: i32, _spec_str: &str) -> Result<(), String> {
            Ok(())
        }

        pub fn unregister_all(&mut self) {}
    }

    pub fn set_dwm_dark_titlebar(_hwnd: isize, _dark: bool) {}
    pub fn trim_working_set() {}
    pub fn show_and_focus_window(_hwnd: isize) {}
    pub fn find_and_focus_window(_title: &str) -> bool {
        false
    }

    pub struct DesktopCanvasWindow;

    impl DesktopCanvasWindow {
        pub fn create(_target_rect: Rect, _requested_mode: EmbedMode) -> Result<Self, String> {
            Err("Desktop embedding is only supported on Windows".into())
        }

        pub fn hwnd(&self) -> isize {
            0
        }

        pub fn mode(&self) -> EmbedMode {
            EmbedMode::Window
        }

        pub fn is_alive(&self) -> bool {
            false
        }

        pub fn pump_messages(&self) {}

        pub fn present_rgba(&mut self, _rgba: &[u8], _width: u32, _height: u32) {}
    }

    pub struct SystemTray;

    impl SystemTray {
        pub fn spawn_with_callback<F>(tooltip: &str, _callback: F) -> Result<Self, String>
        where
            F: Fn(crate::TrayAction) + Send + Sync + 'static,
        {
            Self::spawn(tooltip)
        }

        pub fn spawn(_tooltip: &str) -> Result<Self, String> {
            Err("System tray is only supported on Windows".into())
        }

        pub fn try_recv(&self) -> Option<crate::TrayAction> {
            None
        }
    }
}

pub use imp::*;
