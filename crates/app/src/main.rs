#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use ascii_engine::{
    find_wallpaper, render_layout, render_tiles_overlay, Category, CellGrid, GameInput, PetOverlay,
    SceneEngine, TileBox, ALL_WALLPAPERS,
};
use community::{
    check_latest_release, parse_community_index, CommunityIndex, UpdateInfo,
    DEFAULT_COMMUNITY_INDEX_URL,
};
use desktop::{
    enumerate_monitors, find_and_focus_window, refresh_system_wallpaper, show_and_focus_window,
    trim_working_set, virtual_screen, Autostart, DesktopCanvasWindow, EmbedMode, MouseTracker,
    PerfMonitor, ScreenSaverArgs, SingleInstance, SystemStats, SystemTray, TrayAction,
    VisibilityWatcher,
};
use eframe::egui;
use haemocore::{
    tr, CharLook, ColorTheme, Lang, LayoutDoc, LayoutEnvelope, LiveData, MouseState, PetKind,
    PomodoroSnapshot, PostEffects, Rgb, TileSpec, TileType, UiKey,
};
use media::{export_gif_clip, PhotoEffects, PhotoWallpaper};
use renderer::CpuRasterizer;
use settings::{AppSettings, PomodoroState};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Library,
    Editor,
    Schedule,
    Community,
    Settings,
}

#[derive(Clone)]
struct DesktopConfig {
    wallpaper: String,
    char_look: CharLook,
    color_theme: ColorTheme,
    post_effects: PostEffects,
    fps: u32,
    speed: f32,
    font_size: f32,
    pet: PetKind,
    paused: bool,
    pause_on_fullscreen: bool,
    pause_when_covered: bool,
    pause_on_battery: bool,
    embed_mode: EmbedMode,
    span: bool,
    overlay_widgets: bool,
    style_variant: String,
    layout: LayoutDoc,
    live: LiveData,
}

struct DesktopStatus {
    running: bool,
    mode: String,
    error: Option<String>,
}

enum DesktopCmd {
    Update(Box<DesktopConfig>),
    Stop,
}

struct DesktopHostHandle {
    tx: Sender<DesktopCmd>,
    status: Arc<Mutex<DesktopStatus>>,
    join: Option<thread::JoinHandle<()>>,
}

impl DesktopHostHandle {
    fn start(initial: DesktopConfig) -> Self {
        let (tx, rx) = mpsc::channel::<DesktopCmd>();
        let status = Arc::new(Mutex::new(DesktopStatus {
            running: false,
            mode: "Starting...".into(),
            error: None,
        }));
        let st_clone = Arc::clone(&status);

        let join = thread::spawn(move || {
            let monitors = enumerate_monitors();
            let target = if initial.span && monitors.len() > 1 {
                virtual_screen()
            } else {
                monitors
                    .iter()
                    .find(|m| m.primary)
                    .or_else(|| monitors.first())
                    .map(|m| m.bounds)
                    .unwrap_or_else(virtual_screen)
            };

            let mut canvas = match DesktopCanvasWindow::create(target, initial.embed_mode) {
                Ok(c) => c,
                Err(err) => {
                    if let Ok(mut s) = st_clone.lock() {
                        s.running = false;
                        s.mode = "Error".into();
                        s.error = Some(err);
                    }
                    return;
                }
            };

            if let Ok(mut s) = st_clone.lock() {
                s.running = true;
                s.mode = format!("{:?}", canvas.mode());
                s.error = None;
            }

            let mut cfg = initial;
            let mut engine = SceneEngine::new(&cfg.wallpaper);
            engine.layout = cfg.layout.clone();
            let mut grid = CellGrid::new(140, 48);
            let mut rast = CpuRasterizer::new();
            let mut pet = PetOverlay::new(cfg.pet);
            let mut mouse_tracker = MouseTracker::new();
            let vis_watcher = VisibilityWatcher::new();
            let mut last_frame = Instant::now() - Duration::from_secs(1);
            let mut last_vis = Instant::now() - Duration::from_secs(5);
            let mut auto_paused = false;

            loop {
                let mut stop = false;
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        DesktopCmd::Stop => {
                            stop = true;
                            break;
                        }
                        DesktopCmd::Update(next) => {
                            if next.wallpaper != cfg.wallpaper {
                                engine.set_wallpaper(&next.wallpaper);
                            }
                            engine.layout = next.layout.clone();
                            pet.kind = next.pet;
                            cfg = *next;
                        }
                    }
                }
                if stop || !canvas.is_alive() {
                    break;
                }

                canvas.pump_messages();

                if last_vis.elapsed() >= Duration::from_secs(1) {
                    let vis = vis_watcher.check(target, canvas.hwnd());
                    auto_paused = vis.should_pause(
                        cfg.pause_on_fullscreen,
                        cfg.pause_when_covered,
                        cfg.pause_on_battery,
                    );
                    last_vis = Instant::now();
                }

                let target_fps = cfg.fps.clamp(1, 60) as f32;
                let frame_dur = Duration::from_secs_f32(1.0 / target_fps);
                let elapsed = last_frame.elapsed();

                if !cfg.paused && !auto_paused && elapsed >= frame_dur {
                    let dt = elapsed.as_secs_f32().clamp(0.0, 0.1) * cfg.speed;
                    last_frame = Instant::now();
                    engine.time += dt;

                    let style_mul = match cfg.style_variant.as_str() {
                        "detailed" => 1.25_f32,
                        "minimal" => 0.78_f32,
                        _ => 1.0_f32,
                    };
                    let cols = (140.0 * style_mul * (14.0 / cfg.font_size.clamp(8.0, 32.0))).round()
                        as usize;
                    let rows = (48.0 * style_mul * (14.0 / cfg.font_size.clamp(8.0, 32.0))).round()
                        as usize;
                    grid.resize(cols.clamp(64, 220), rows.clamp(24, 88));

                    let mouse = mouse_tracker.poll(target, canvas.hwnd(), dt);
                    if cfg.wallpaper == "kacheln" {
                        render_layout(&mut grid, &engine.layout, engine.time, &cfg.live, &mouse);
                    } else {
                        engine.render(&mut grid, &cfg.live, &mouse);
                        if cfg.overlay_widgets {
                            render_tiles_overlay(&mut grid, &engine.layout, engine.time, &cfg.live);
                        }
                    }

                    if cfg.pet != PetKind::None {
                        pet.update(dt, &mouse, false);
                        pet.render(&mut grid, engine.time);
                    }

                    grid.apply_look_and_theme(cfg.char_look, &cfg.color_theme);
                    rast.rasterize(&grid, 8, 14, cfg.post_effects);
                    canvas.present_rgba(&rast.rgba, rast.width, rast.height);
                } else {
                    thread::sleep(Duration::from_millis(16));
                }
            }

            drop(canvas);
            if let Ok(mut s) = st_clone.lock() {
                s.running = false;
                s.mode = "Stopped".into();
            }
        });

        Self {
            tx,
            status,
            join: Some(join),
        }
    }

    fn update(&self, cfg: DesktopConfig) {
        let _ = self.tx.send(DesktopCmd::Update(Box::new(cfg)));
    }

    fn status(&self) -> (bool, String, Option<String>) {
        self.status
            .lock()
            .map(|s| (s.running, s.mode.clone(), s.error.clone()))
            .unwrap_or((false, "Unknown".into(), None))
    }

    fn stop(&mut self) {
        let _ = self.tx.send(DesktopCmd::Stop);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for DesktopHostHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn apply_modern_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    let bg_base = egui::Color32::from_rgb(13, 16, 23);
    let bg_panel = egui::Color32::from_rgb(18, 22, 31);
    let bg_card = egui::Color32::from_rgb(24, 29, 41);
    let bg_hover = egui::Color32::from_rgb(35, 42, 58);
    let accent = egui::Color32::from_rgb(255, 92, 92);

    visuals.window_fill = bg_base;
    visuals.panel_fill = bg_base;
    visuals.extreme_bg_color = egui::Color32::from_rgb(10, 12, 18);
    visuals.faint_bg_color = bg_panel;

    visuals.widgets.noninteractive.bg_fill = bg_panel;
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(38, 45, 62));
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = bg_card;
    visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(44, 52, 70));
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = bg_hover;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, accent);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);

    visuals.widgets.active.bg_fill = accent;
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5_f32, egui::Color32::WHITE);
    visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);

    visuals.selection.bg_fill = egui::Color32::from_rgb(198, 62, 62);
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(12);
    ctx.set_style(style);
}

fn install_crash_logger() {
    std::panic::set_hook(Box::new(|info| {
        let log_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("HaemoASCII");
        let _ = std::fs::create_dir_all(&log_dir);
        let log_path = log_dir.join("crash.log");
        let msg = format!(
            "[{}] HaemoASCII v{} panic: {info}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            env!("CARGO_PKG_VERSION")
        );
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
    }));
}

fn main() -> eframe::Result<()> {
    install_crash_logger();
    let args = ScreenSaverArgs::parse_env();

    if args.preview_hwnd.is_some() {
        return Ok(());
    }
    if args.benchmark {
        run_benchmark(args.quick);
        return Ok(());
    }
    if let Some((id, out)) = &args.render_preview {
        if let Err(e) = if out.to_ascii_lowercase().ends_with(".gif") {
            render_preview_gif(id, out)
        } else {
            render_preview_png(id, out)
        } {
            eprintln!("Render error: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }

    // Enforce single running instance for GUI mode; focus existing window if already running.
    let _single_instance = SingleInstance::acquire();
    if !args.screensaver && _single_instance.is_already_running() {
        find_and_focus_window("HaemoASCII — Native Rust ASCII Live Wallpaper");
        return Ok(());
    }

    let is_screensaver = args.screensaver;
    let start_in_tray = args.tray;
    let mut app_settings = AppSettings::load();
    let autostart_desktop =
        args.wallpaper.is_some() || start_in_tray || app_settings.auto_restore_desktop;
    if let Some(id) = args.wallpaper {
        if find_wallpaper(&id).is_some() {
            app_settings.wallpaper = id;
        }
    }

    let app_icon = std::sync::Arc::new(egui::IconData {
        rgba: haemocore::app_icon_rgba(64),
        width: 64,
        height: 64,
    });

    let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(ref mut create) = wgpu_options.wgpu_setup {
        create.power_preference = eframe::wgpu::PowerPreference::LowPower;
        create.instance_descriptor.backends = eframe::wgpu::Backends::DX12
            | eframe::wgpu::Backends::GL
            | eframe::wgpu::Backends::VULKAN;
        create.device_descriptor = Arc::new(|adapter| eframe::wgpu::DeviceDescriptor {
            label: Some("HaemoASCII LowMem Device"),
            required_features: eframe::wgpu::Features::empty(),
            required_limits: adapter
                .limits()
                .using_resolution(eframe::wgpu::Limits::downlevel_webgl2_defaults()),
            memory_hints: eframe::wgpu::MemoryHints::MemoryUsage,
        });
    }

    let native_options = if is_screensaver {
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("HaemoASCII Screensaver")
                .with_icon(app_icon)
                .with_fullscreen(true)
                .with_decorations(false),
            wgpu_options,
            ..Default::default()
        }
    } else {
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("HaemoASCII — Native Rust ASCII Live Wallpaper")
                .with_icon(app_icon)
                .with_inner_size([1320.0, 840.0])
                .with_min_inner_size([980.0, 640.0])
                .with_visible(!start_in_tray),
            wgpu_options,
            ..Default::default()
        }
    };

    eframe::run_native(
        "HaemoASCII",
        native_options,
        Box::new(move |cc| {
            apply_modern_theme(&cc.egui_ctx);
            Ok(Box::new(HaemoApp::new(
                cc,
                app_settings,
                is_screensaver,
                autostart_desktop,
                start_in_tray,
            )))
        }),
    )
}

fn render_preview_png(wallpaper_id: &str, out_path: &str) -> Result<(), String> {
    let mut engine = SceneEngine::new(wallpaper_id);
    engine.time = 2.4;
    let mut grid = CellGrid::new(120, 42);
    let live = demo_live_data();
    let mouse = MouseState {
        x: 0.55,
        y: 0.45,
        inside: true,
        down: false,
        click_pulse: 0.0,
    };
    if wallpaper_id == "kacheln" {
        let layout = LayoutDoc::default_layout();
        render_layout(&mut grid, &layout, engine.time, &live, &mouse);
    } else {
        engine.render(&mut grid, &live, &mouse);
    }
    let mut rast = CpuRasterizer::new();
    rast.rasterize(&grid, 8, 14, PostEffects::default());
    rast.save_png(std::path::Path::new(out_path))?;
    println!("Saved {out_path} ({}x{})", rast.width, rast.height);
    Ok(())
}

fn render_preview_gif(wallpaper_id: &str, out_path: &str) -> Result<(), String> {
    let mut engine = SceneEngine::new(wallpaper_id);
    let mut grid = CellGrid::new(96, 32);
    let live = demo_live_data();
    let layout = LayoutDoc::default_layout();
    let mut rast = CpuRasterizer::new();
    let fx = PostEffects {
        glow: 0.35,
        ..Default::default()
    };

    let frame_count = 36usize;
    let dt = 0.085_f32;
    let mut frames = Vec::with_capacity(frame_count);
    for i in 0..frame_count {
        engine.time = 1.0 + i as f32 * dt;
        let mouse = MouseState {
            x: 0.5 + 0.18 * (i as f32 * 0.17).sin(),
            y: 0.46 + 0.08 * (i as f32 * 0.22).cos(),
            inside: true,
            down: false,
            click_pulse: 0.0,
        };
        if wallpaper_id == "kacheln" {
            render_layout(&mut grid, &layout, engine.time, &live, &mouse);
        } else {
            engine.render(&mut grid, &live, &mouse);
        }
        rast.rasterize(&grid, 6, 10, fx);
        frames.push(rast.rgba.clone());
    }

    export_gif_clip(
        std::path::Path::new(out_path),
        &frames,
        rast.width,
        rast.height,
        75,
    )?;
    println!(
        "Saved {out_path} ({}x{}, {} frames)",
        rast.width, rast.height, frame_count
    );
    Ok(())
}

fn demo_live_data() -> LiveData {
    let mut live = LiveData::default();
    live.system.cpu_pct = 14.0;
    live.system.ram_pct = 42.0;
    live.system.ram_used_gb = 6.6;
    live.system.ram_total_gb = 15.7;
    live.system.disk_pct = 58.0;
    live.system.battery_pct = 92.0;
    live.system.charging = true;
    live.media.title = "Midnight Terminal".into();
    live.media.artist = "HaemoASCII".into();
    live.media.playing = true;
    live.media.position_sec = 74.0;
    live.media.duration_sec = 212.0;
    for (i, b) in live.audio_bands.iter_mut().enumerate() {
        let x = i as f32 / 48.0;
        *b = (0.35 + 0.5 * (x * 11.0).sin().abs() * (1.0 - x * 0.5)).clamp(0.0, 1.0);
    }
    live.has_audio = true;
    live
}

fn run_benchmark(quick: bool) {
    let start = Instant::now();
    let profiles: &[&str] = if quick {
        &["matrix", "torus", "kacheln", "polarlicht"]
    } else {
        &[
            "matrix",
            "torus",
            "polarlicht",
            "kirschbluete",
            "kacheln",
            "spiel-schlange",
            "musik",
            "plasma",
        ]
    };
    let frames = if quick { 40usize } else { 150usize };
    let mut grid = CellGrid::new(120, 40);
    let mut rast = CpuRasterizer::new();
    let live = demo_live_data();
    let mouse = MouseState {
        x: 0.5,
        y: 0.5,
        inside: true,
        down: false,
        click_pulse: 0.0,
    };
    let layout = LayoutDoc::default_layout();
    let mut engine = SceneEngine::new("matrix");
    let fx = PostEffects {
        scan: 0.25,
        vignette: 0.3,
        glow: 0.45,
        ..Default::default()
    };

    let init_ms = start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "HaemoASCII Headless Benchmark ({}x{} grid, {frames} frames/profile)",
        grid.cols, grid.rows
    );
    println!("Init time: {init_ms:.2} ms");
    println!(
        "{:<18} {:>12} {:>12} {:>12}",
        "Wallpaper", "Scene (ms)", "Rast (ms)", "Total FPS"
    );
    println!("{}", "-".repeat(58));

    let mut perf = PerfMonitor::new();
    for &id in profiles {
        engine.set_wallpaper(id);
        let t_scene0 = Instant::now();
        for f in 0..frames {
            engine.time = f as f32 * (1.0 / 60.0);
            if id == "kacheln" {
                render_layout(&mut grid, &layout, engine.time, &live, &mouse);
            } else {
                engine.render(&mut grid, &live, &mouse);
            }
        }
        let scene_ms = (t_scene0.elapsed().as_secs_f64() * 1000.0) / frames as f64;

        let t_rast0 = Instant::now();
        let rast_n = frames.min(30);
        for _ in 0..rast_n {
            let _ = rast.rasterize(&grid, 6, 10, fx);
        }
        let rast_ms = (t_rast0.elapsed().as_secs_f64() * 1000.0) / rast_n as f64;
        let fps = 1000.0 / (scene_ms + rast_ms).max(0.001);
        println!("{id:<18} {scene_ms:>12.3} {rast_ms:>12.3} {fps:>12.1}");
    }

    let snap = perf.sample();
    println!("{}", "-".repeat(58));
    println!(
        "Process Working Set: {:.1} MB | Private: {:.1} MB | Catalog: {} wallpapers",
        snap.working_set_mb,
        snap.private_mb,
        ALL_WALLPAPERS.len()
    );
}

struct HaemoApp {
    settings: AppSettings,
    tab: NavTab,
    search: String,
    category_filter: Option<Category>,
    engine: SceneEngine,
    grid: CellGrid,
    rast: CpuRasterizer,
    preview_tex: Option<egui::TextureHandle>,
    thumb_cache: HashMap<String, egui::TextureHandle>,
    thumb_rast: CpuRasterizer,
    thumb_grid: CellGrid,
    thumb_engine: SceneEngine,
    thumb_budget_remaining: usize,
    hovered_card: Option<String>,
    hover_anim_time: f32,
    pet: PetOverlay,
    pomodoro: PomodoroState,
    sys_stats: SystemStats,
    perf: PerfMonitor,
    live: LiveData,
    last_stats_poll: Instant,
    last_frame_gen: Instant,
    last_playlist_step: Instant,
    mouse: MouseState,
    tile_boxes: Vec<TileBox>,
    selected_tile: Option<usize>,
    dragging_tile: Option<usize>,
    photo_wallpaper: Option<PhotoWallpaper>,
    status_toast: Option<(String, Instant)>,
    community_index: Option<CommunityIndex>,
    community_status: String,
    update_info: Option<UpdateInfo>,
    update_status: String,
    is_screensaver: bool,
    start_time: Instant,
    autostart_enabled: bool,
    last_fps_ms: f32,
    desktop_host: Option<DesktopHostHandle>,
    tray: Option<SystemTray>,
    hidden_in_tray: bool,
    allow_exit: bool,
    tray_restore_flag: Arc<AtomicBool>,
    tray_exit_flag: Arc<AtomicBool>,
    tray_pause_flag: Arc<AtomicBool>,
    tray_next_flag: Arc<AtomicBool>,
    gallery_hwnd: isize,
}

impl HaemoApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        settings: AppSettings,
        is_screensaver: bool,
        autostart_desktop: bool,
        start_in_tray: bool,
    ) -> Self {
        let mut engine = SceneEngine::new(&settings.wallpaper);
        engine.layout = settings.layout.clone();
        let pet = PetOverlay::new(settings.pet);
        let autostart_enabled = Autostart::is_enabled();

        let tray_restore_flag = Arc::new(AtomicBool::new(false));
        let tray_exit_flag = Arc::new(AtomicBool::new(false));
        let tray_pause_flag = Arc::new(AtomicBool::new(false));
        let tray_next_flag = Arc::new(AtomicBool::new(false));

        let tray = if is_screensaver {
            None
        } else {
            let ctx_cb = cc.egui_ctx.clone();
            let rf = Arc::clone(&tray_restore_flag);
            let ef = Arc::clone(&tray_exit_flag);
            let pf = Arc::clone(&tray_pause_flag);
            let nf = Arc::clone(&tray_next_flag);
            SystemTray::spawn_with_callback("HaemoASCII", move |action| match action {
                TrayAction::OpenGallery => {
                    rf.store(true, Ordering::SeqCst);
                    ctx_cb.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx_cb.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx_cb.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx_cb.request_repaint();
                }
                TrayAction::TogglePause => {
                    pf.store(true, Ordering::SeqCst);
                    ctx_cb.request_repaint();
                }
                TrayAction::NextWallpaper => {
                    nf.store(true, Ordering::SeqCst);
                    ctx_cb.request_repaint();
                }
                TrayAction::Exit => {
                    ef.store(true, Ordering::SeqCst);
                    refresh_system_wallpaper();
                    std::process::exit(0);
                }
            })
            .ok()
        };
        let mut app = Self {
            settings,
            tab: NavTab::Library,
            search: String::new(),
            category_filter: None,
            engine,
            grid: CellGrid::new(96, 36),
            rast: CpuRasterizer::new(),
            preview_tex: None,
            thumb_cache: HashMap::new(),
            thumb_rast: CpuRasterizer::new(),
            thumb_grid: CellGrid::new(44, 16),
            thumb_engine: SceneEngine::new("matrix"),
            thumb_budget_remaining: 4,
            hovered_card: None,
            hover_anim_time: 1.6,
            pet,
            pomodoro: PomodoroState::default(),
            sys_stats: SystemStats::new(),
            perf: PerfMonitor::new(),
            live: LiveData::default(),
            last_stats_poll: Instant::now() - Duration::from_secs(5),
            last_frame_gen: Instant::now() - Duration::from_secs(1),
            last_playlist_step: Instant::now(),
            mouse: MouseState::default(),
            tile_boxes: Vec::new(),
            selected_tile: Some(0),
            dragging_tile: None,
            photo_wallpaper: None,
            status_toast: None,
            community_index: None,
            community_status:
                "Click Check Schema to load/validate the static AsciiLive community index.".into(),
            update_info: None,
            update_status: String::new(),
            is_screensaver,
            start_time: Instant::now(),
            autostart_enabled,
            last_fps_ms: 0.0,
            desktop_host: None,
            tray,
            hidden_in_tray: start_in_tray,
            allow_exit: false,
            tray_restore_flag,
            tray_exit_flag,
            tray_pause_flag,
            tray_next_flag,
            gallery_hwnd: 0,
        };
        if autostart_desktop && !is_screensaver {
            app.apply_to_desktop();
        }
        app
    }

    fn current_desktop_config(&self) -> DesktopConfig {
        DesktopConfig {
            wallpaper: self.settings.wallpaper.clone(),
            char_look: self.settings.char_look,
            color_theme: self.settings.color_theme.clone(),
            post_effects: self.settings.post_effects,
            fps: self.settings.target_fps(),
            speed: self.settings.speed,
            font_size: self.settings.font_size,
            pet: self.settings.pet,
            paused: self.settings.paused,
            pause_on_fullscreen: self.settings.pause_on_fullscreen,
            pause_when_covered: self.settings.pause_when_covered,
            pause_on_battery: self.settings.pause_on_battery,
            embed_mode: EmbedMode::from_str_id(&self.settings.embed_mode),
            span: self.settings.span,
            overlay_widgets: self.settings.overlay_widgets,
            style_variant: self.settings.style_variant.clone(),
            layout: self.engine.layout.clone(),
            live: self.live.clone(),
        }
    }

    fn apply_to_desktop(&mut self) {
        let cfg = self.current_desktop_config();
        if let Some(host) = &self.desktop_host {
            let (running, _, _) = host.status();
            if running {
                host.update(cfg);
                self.toast(format!("Updated live desktop: {}", self.settings.wallpaper));
                return;
            }
        }
        let host = DesktopHostHandle::start(cfg);
        self.desktop_host = Some(host);
        self.toast(format!(
            "Started desktop wallpaper: {}",
            self.settings.wallpaper
        ));
    }

    fn sync_desktop_if_running(&self) {
        if let Some(host) = &self.desktop_host {
            host.update(self.current_desktop_config());
        }
    }

    fn stop_desktop(&mut self) {
        if let Some(mut host) = self.desktop_host.take() {
            host.stop();
            self.toast("Stopped desktop wallpaper and restored system background");
        }
    }

    fn lang(&self) -> Lang {
        Lang::from_code(&self.settings.language)
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn save_settings(&mut self) {
        self.settings.layout = self.engine.layout.clone();
        self.sync_desktop_if_running();
        match self.settings.save() {
            Ok(()) => self.toast("Settings saved"),
            Err(e) => self.toast(format!("Save error: {e}")),
        }
    }

    fn select_wallpaper(&mut self, id: &str, also_apply_desktop: bool) {
        self.settings.wallpaper = id.to_string();
        self.engine.set_wallpaper(id);
        self.photo_wallpaper = None;
        let _ = self.settings.save();
        if also_apply_desktop {
            self.apply_to_desktop();
        } else {
            self.sync_desktop_if_running();
        }
    }

    fn pick_random_wallpaper(&mut self) {
        let count = ALL_WALLPAPERS.len();
        if count == 0 {
            return;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        let idx = (nanos + self.engine.time.to_bits() as usize) % count;
        let id = ALL_WALLPAPERS[idx].id;
        self.select_wallpaper(id, true);
        self.toast(format!("Random wallpaper: {id}"));
    }

    fn step_playlist(&mut self, dir: isize) {
        let len = self.settings.playlist.items.len();
        if len == 0 {
            return;
        }
        let cur = self.settings.playlist.current_index as isize;
        let next = (cur + dir).rem_euclid(len as isize) as usize;
        self.settings.playlist.current_index = next;
        let next_id = self.settings.playlist.items[next].clone();
        self.select_wallpaper(&next_id, true);
        self.last_playlist_step = Instant::now();
    }

    fn poll_live_data(&mut self) {
        if self.last_stats_poll.elapsed() >= Duration::from_secs(1) {
            self.live.system = self.sys_stats.sample();
            self.pomodoro.tick(1.0);
            self.live.pomodoro = PomodoroSnapshot {
                running: self.pomodoro.running,
                elapsed_sec: self.pomodoro.elapsed_sec,
            };
            self.last_stats_poll = Instant::now();
            if self.settings.overlay_widgets
                || self.settings.wallpaper == "kacheln"
                || self.settings.wallpaper == "musik"
            {
                self.sync_desktop_if_running();
            }
        }

        if self.settings.playlist.enabled && !self.settings.day_night.enabled {
            let interval = self.settings.playlist.interval_minutes.max(1) as u64 * 60;
            if self.last_playlist_step.elapsed() >= Duration::from_secs(interval) {
                self.step_playlist(1);
            }
        }
    }

    fn update_preview_frame(&mut self, ctx: &egui::Context) {
        let target_fps = self.settings.target_fps().max(1) as f32;
        let frame_interval = Duration::from_secs_f32(1.0 / target_fps);
        if self.settings.paused || self.last_frame_gen.elapsed() < frame_interval {
            return;
        }
        let dt = self.last_frame_gen.elapsed().as_secs_f32().clamp(0.0, 0.1) * self.settings.speed;
        self.last_frame_gen = Instant::now();
        let t0 = Instant::now();

        self.engine.time += dt;
        let style_mul = match self.settings.style_variant.as_str() {
            "detailed" => 1.25_f32,
            "minimal" => 0.78_f32,
            _ => 1.0_f32,
        };
        let cols = (112.0 * style_mul * (16.0 / self.settings.font_size.clamp(8.0, 32.0))).round()
            as usize;
        let rows =
            (38.0 * style_mul * (16.0 / self.settings.font_size.clamp(8.0, 32.0))).round() as usize;
        self.grid.resize(cols.clamp(56, 200), rows.clamp(22, 76));

        // Feed live keyboard controls into built-in arcade games.
        let game_input = ctx.input(|i| GameInput {
            left: i.key_down(egui::Key::ArrowLeft) || i.key_down(egui::Key::A),
            right: i.key_down(egui::Key::ArrowRight) || i.key_down(egui::Key::D),
            up: i.key_down(egui::Key::ArrowUp) || i.key_down(egui::Key::W),
            down: i.key_down(egui::Key::ArrowDown) || i.key_down(egui::Key::S),
            action: i.key_down(egui::Key::Space),
            restart: i.key_down(egui::Key::R),
        });
        self.engine.set_game_input(game_input);

        if let Some(photo) = &self.photo_wallpaper {
            photo.render_into(
                &mut self.grid,
                self.settings.char_look,
                PhotoEffects {
                    water: true,
                    ..Default::default()
                },
                self.engine.time,
            );
            if self.settings.overlay_widgets || self.tab == NavTab::Editor {
                self.tile_boxes = render_tiles_overlay(
                    &mut self.grid,
                    &self.engine.layout,
                    self.engine.time,
                    &self.live,
                );
            }
        } else if self.settings.wallpaper == "kacheln" {
            self.tile_boxes = render_layout(
                &mut self.grid,
                &self.engine.layout,
                self.engine.time,
                &self.live,
                &self.mouse,
            );
        } else {
            self.engine.render(&mut self.grid, &self.live, &self.mouse);
            if self.settings.overlay_widgets || self.tab == NavTab::Editor {
                self.tile_boxes = render_tiles_overlay(
                    &mut self.grid,
                    &self.engine.layout,
                    self.engine.time,
                    &self.live,
                );
            }
        }

        if self.settings.pet != PetKind::None {
            self.pet.kind = self.settings.pet;
            self.pet.update(dt, &self.mouse, false);
            self.pet.render(&mut self.grid, self.engine.time);
        }

        self.grid
            .apply_look_and_theme(self.settings.char_look, &self.settings.color_theme);

        self.rast
            .rasterize(&self.grid, 6, 10, self.settings.post_effects);
        let img = egui::ColorImage::from_rgba_unmultiplied(
            [self.rast.width as usize, self.rast.height as usize],
            &self.rast.rgba,
        );
        if let Some(tex) = &mut self.preview_tex {
            tex.set(img, egui::TextureOptions::LINEAR);
        } else {
            self.preview_tex =
                Some(ctx.load_texture("haemo_preview", img, egui::TextureOptions::LINEAR));
        }

        self.last_fps_ms = t0.elapsed().as_secs_f32() * 1000.0;
    }

    fn get_or_render_thumb(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        animate_hover: bool,
    ) -> Option<egui::TextureHandle> {
        if !animate_hover {
            if let Some(tex) = self.thumb_cache.get(id) {
                return Some(tex.clone());
            }
            if self.thumb_budget_remaining == 0 {
                return None;
            }
            self.thumb_budget_remaining -= 1;
        }
        if self.thumb_cache.len() >= 24 && !self.thumb_cache.contains_key(id) {
            if let Some(first_key) = self.thumb_cache.keys().next().cloned() {
                self.thumb_cache.remove(&first_key);
            }
        }
        self.thumb_engine.set_wallpaper(id);
        self.thumb_engine.time = if animate_hover {
            self.hover_anim_time
        } else {
            1.8
        };
        self.thumb_engine
            .render(&mut self.thumb_grid, &self.live, &MouseState::default());
        self.thumb_rast
            .rasterize(&self.thumb_grid, 4, 7, PostEffects::default());
        let img = egui::ColorImage::from_rgba_unmultiplied(
            [
                self.thumb_rast.width as usize,
                self.thumb_rast.height as usize,
            ],
            &self.thumb_rast.rgba,
        );
        if let Some(existing) = self.thumb_cache.get_mut(id) {
            existing.set(img, egui::TextureOptions::LINEAR);
            return Some(existing.clone());
        }
        let tex = ctx.load_texture(format!("thumb_{id}"), img, egui::TextureOptions::LINEAR);
        self.thumb_cache.insert(id.to_string(), tex.clone());
        Some(tex)
    }

    fn export_gif(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("GIF Animation", &["gif"])
            .set_file_name(format!("{}.gif", self.settings.wallpaper))
            .save_file()
        else {
            return;
        };
        let mut frames = Vec::new();
        let mut engine = SceneEngine::new(&self.settings.wallpaper);
        let mut grid = CellGrid::new(64, 24);
        let mut rast = CpuRasterizer::new();
        for i in 0..20 {
            engine.time = i as f32 * 0.1;
            engine.render(&mut grid, &self.live, &MouseState::default());
            let rgba = rast
                .rasterize(&grid, 5, 8, self.settings.post_effects)
                .to_vec();
            frames.push(rgba);
        }
        match export_gif_clip(&path, &frames, rast.width, rast.height, 80) {
            Ok(()) => self.toast(format!("Exported GIF to {}", path.display())),
            Err(e) => self.toast(format!("GIF export failed: {e}")),
        }
    }

    fn import_photo(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "webp", "gif"])
            .pick_file()
        else {
            return;
        };
        match PhotoWallpaper::load_file(&path) {
            Ok(photo) => {
                self.photo_wallpaper = Some(photo);
                self.toast(format!("Imported {}", path.display()));
            }
            Err(e) => self.toast(format!("Import failed: {e}")),
        }
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.heading(
                egui::RichText::new("HAEMO//ASCII")
                    .strong()
                    .size(20.0)
                    .color(egui::Color32::from_rgb(255, 92, 92)),
            );
            ui.label(egui::RichText::new("v0.1.0 • Pure Rust").weak().small());
            ui.add_space(6.0);
            ui.separator();

            for (tab, label) in [
                (NavTab::Library, tr(lang, UiKey::Library)),
                (NavTab::Editor, tr(lang, UiKey::Editor)),
                (NavTab::Schedule, "Schedule"),
                (NavTab::Community, tr(lang, UiKey::Community)),
                (NavTab::Settings, tr(lang, UiKey::Settings)),
            ] {
                let selected = self.tab == tab;
                let btn = egui::Button::new(egui::RichText::new(label).size(14.0))
                    .selected(selected)
                    .min_size(egui::vec2(ui.available_width(), 32.0));
                if ui.add(btn).clicked() {
                    self.tab = tab;
                }
            }

            ui.separator();
            let (is_running, mode, err) = self
                .desktop_host
                .as_ref()
                .map(|h| h.status())
                .unwrap_or((false, "Stopped".into(), None));

            let status_color = if is_running {
                egui::Color32::from_rgb(55, 225, 115)
            } else if err.is_some() {
                egui::Color32::from_rgb(255, 100, 100)
            } else {
                egui::Color32::from_gray(160)
            };

            egui::Frame::new()
                .fill(egui::Color32::from_rgb(24, 29, 41))
                .corner_radius(8)
                .inner_margin(8.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(if is_running {
                            "● DESKTOP LIVE"
                        } else {
                            "○ DESKTOP OFF"
                        })
                        .strong()
                        .small()
                        .color(status_color),
                    );
                    ui.label(egui::RichText::new(format!("Mode: {mode}")).small().weak());
                    if let Some(e) = err {
                        ui.label(
                            egui::RichText::new(e)
                                .small()
                                .color(egui::Color32::from_rgb(255, 120, 120)),
                        );
                    }
                });

            ui.add_space(4.0);
            if is_running {
                if ui
                    .add(
                        egui::Button::new("Stop Desktop")
                            .min_size(egui::vec2(ui.available_width(), 30.0)),
                    )
                    .clicked()
                {
                    self.stop_desktop();
                }
            } else if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Apply to Desktop")
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(214, 65, 65))
                    .min_size(egui::vec2(ui.available_width(), 32.0)),
                )
                .clicked()
            {
                self.apply_to_desktop();
            }

            ui.horizontal(|ui| {
                let pause_lbl = if self.settings.paused {
                    tr(lang, UiKey::Resume)
                } else {
                    tr(lang, UiKey::Pause)
                };
                if ui
                    .add(egui::Button::new(pause_lbl).min_size(egui::vec2(82.0, 28.0)))
                    .clicked()
                {
                    self.settings.paused = !self.settings.paused;
                    self.sync_desktop_if_running();
                }
                if ui
                    .add(egui::Button::new("Next").min_size(egui::vec2(82.0, 28.0)))
                    .clicked()
                {
                    self.step_playlist(1);
                }
            });
            if ui
                .add(
                    egui::Button::new("Random Wallpaper")
                        .min_size(egui::vec2(ui.available_width(), 28.0)),
                )
                .clicked()
            {
                self.pick_random_wallpaper();
            }

            ui.separator();
            if ui
                .add(
                    egui::Button::new(tr(lang, UiKey::ImportPhoto))
                        .min_size(egui::vec2(ui.available_width(), 28.0)),
                )
                .clicked()
            {
                self.import_photo();
            }
            if ui
                .add(
                    egui::Button::new(tr(lang, UiKey::ExportGif))
                        .min_size(egui::vec2(ui.available_width(), 28.0)),
                )
                .clicked()
            {
                self.export_gif();
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.add_space(4.0);
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Quit App").small())
                            .min_size(egui::vec2(ui.available_width(), 24.0)),
                    )
                    .clicked()
                {
                    self.allow_exit = true;
                    self.stop_desktop();
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.label(
                    egui::RichText::new(format!("Frame: {:.2} ms", self.last_fps_ms))
                        .small()
                        .weak(),
                );
                ui.label(
                    egui::RichText::new(format!("Active: {}", self.settings.wallpaper))
                        .small()
                        .weak(),
                );
            });
        });
    }

    fn render_live_preview_box(&mut self, ui: &mut egui::Ui, target_w: f32, target_h: f32) {
        if let Some(tex) = &self.preview_tex {
            let aspect = tex.size_vec2().x / tex.size_vec2().y.max(1.0);
            let mut w = target_w;
            let mut h = w / aspect.max(0.5);
            if h > target_h {
                h = target_h;
                w = h * aspect;
            }
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click_and_drag());
            ui.painter()
                .rect_filled(rect.expand(2.0), 8.0, egui::Color32::from_rgb(38, 45, 62));
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );

            if let Some(pos) = resp.hover_pos().or_else(|| resp.interact_pointer_pos()) {
                self.mouse.x = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                self.mouse.y = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                self.mouse.inside = true;
            } else {
                self.mouse.inside = false;
            }
            self.mouse.down = resp.is_pointer_button_down_on();
            if resp.clicked() {
                self.mouse.click_pulse = 1.0;
            } else {
                self.mouse.click_pulse = (self.mouse.click_pulse - 0.08).max(0.0);
            }

            if self.tab == NavTab::Editor {
                for (idx, b) in self.tile_boxes.iter().enumerate() {
                    let tr = egui::Rect::from_min_max(
                        egui::pos2(
                            rect.left() + b.x0 * rect.width(),
                            rect.top() + b.y0 * rect.height(),
                        ),
                        egui::pos2(
                            rect.left() + b.x1 * rect.width(),
                            rect.top() + b.y1 * rect.height(),
                        ),
                    );
                    let stroke_color = if self.selected_tile == Some(idx) {
                        egui::Color32::from_rgb(255, 190, 60)
                    } else {
                        egui::Color32::from_rgba_premultiplied(120, 200, 255, 110)
                    };
                    ui.painter().rect_stroke(
                        tr,
                        2.0,
                        egui::Stroke::new(1.5_f32, stroke_color),
                        egui::StrokeKind::Inside,
                    );
                }

                if resp.drag_started() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let nx = (pos.x - rect.left()) / rect.width().max(1.0);
                        let ny = (pos.y - rect.top()) / rect.height().max(1.0);
                        self.dragging_tile = self
                            .tile_boxes
                            .iter()
                            .position(|b| nx >= b.x0 && nx <= b.x1 && ny >= b.y0 && ny <= b.y1);
                        if self.dragging_tile.is_some() {
                            self.selected_tile = self.dragging_tile;
                        }
                    }
                }
                if resp.dragged() {
                    if let Some(idx) = self.dragging_tile {
                        if let Some(tile) = self.engine.layout.tiles.get_mut(idx) {
                            let delta = resp.drag_delta();
                            tile.x = (tile.x + delta.x / rect.width().max(1.0)).clamp(0.05, 0.95);
                            tile.y = (tile.y + delta.y / rect.height().max(1.0)).clamp(0.05, 0.95);
                            if (tile.x - 0.5).abs() < 0.015 {
                                tile.x = 0.5;
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(rect.center().x, rect.top()),
                                        egui::pos2(rect.center().x, rect.bottom()),
                                    ],
                                    egui::Stroke::new(
                                        1.0_f32,
                                        egui::Color32::from_rgb(255, 100, 100),
                                    ),
                                );
                            }
                            if (tile.y - 0.5).abs() < 0.015 {
                                tile.y = 0.5;
                                ui.painter().line_segment(
                                    [
                                        egui::pos2(rect.left(), rect.center().y),
                                        egui::pos2(rect.right(), rect.center().y),
                                    ],
                                    egui::Stroke::new(
                                        1.0_f32,
                                        egui::Color32::from_rgb(255, 100, 100),
                                    ),
                                );
                            }
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.dragging_tile = None;
                    self.sync_desktop_if_running();
                }
            }
        }
    }

    fn render_library_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Hero Banner: Live Preview on Left + Quick Inspector on Right (no wasted black void)
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(18, 22, 31))
            .stroke(egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgb(38, 45, 62),
            ))
            .corner_radius(10)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let preview_w = (ui.available_width() * 0.54).clamp(320.0, 560.0);
                    self.render_live_preview_box(ui, preview_w, 250.0);
                    ui.add_space(12.0);

                    ui.vertical(|ui| {
                        let meta = find_wallpaper(&self.settings.wallpaper);
                        let title = meta.map(|m| m.name).unwrap_or(&self.settings.wallpaper);
                        let cat = meta
                            .map(|m| format!("{:?}", m.category))
                            .unwrap_or_default();
                        let desc = meta.map(|m| m.description).unwrap_or("");

                        ui.heading(egui::RichText::new(title).strong().size(20.0));
                        ui.label(
                            egui::RichText::new(format!("{} • {cat}", self.settings.wallpaper))
                                .small()
                                .color(egui::Color32::from_rgb(255, 120, 120)),
                        );
                        if !desc.is_empty() {
                            ui.label(egui::RichText::new(desc).small().weak());
                        }
                        ui.add_space(4.0);

                        let mut changed = false;
                        ui.horizontal(|ui| {
                            ui.label("Look:");
                            egui::ComboBox::from_id_salt("hero_look")
                                .selected_text(self.settings.char_look.display_name())
                                .show_ui(ui, |ui| {
                                    for &look in CharLook::ALL {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.char_look,
                                                look,
                                                look.display_name(),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                });
                            ui.label("Theme:");
                            let cur_id = self.settings.color_theme.id();
                            egui::ComboBox::from_id_salt("hero_theme")
                                .selected_text(if cur_id.is_empty() {
                                    "Original"
                                } else {
                                    cur_id.as_str()
                                })
                                .show_ui(ui, |ui| {
                                    for &(id, label, _) in ColorTheme::PRESETS {
                                        if ui
                                            .selectable_value(
                                                &mut self.settings.color_theme,
                                                ColorTheme::from_str_id(id),
                                                label,
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    }
                                });
                        });

                        if ui
                            .add(
                                egui::Slider::new(&mut self.settings.post_effects.glow, 0.0..=1.0)
                                    .text("Glow"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.settings.speed, 0.2..=3.0)
                                    .text("Speed"),
                            )
                            .changed()
                        {
                            changed = true;
                        }

                        ui.horizontal(|ui| {
                            ui.label("FPS:");
                            for p in ["saver", "balanced", "smooth", "max", "custom"] {
                                if ui
                                    .selectable_value(&mut self.settings.fps_profile, p.into(), p)
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                            if self.settings.fps_profile == "custom"
                                && ui
                                    .add(
                                        egui::Slider::new(&mut self.settings.custom_fps, 1..=144)
                                            .suffix(" FPS"),
                                    )
                                    .changed()
                            {
                                changed = true;
                            }
                        });

                        ui.horizontal(|ui| {
                            ui.label("Style:");
                            for (id, label) in [
                                ("detailed", "Detailed"),
                                ("standard", "Standard"),
                                ("minimal", "Minimal"),
                            ] {
                                if ui
                                    .selectable_value(
                                        &mut self.settings.style_variant,
                                        id.into(),
                                        label,
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                            if ui
                                .checkbox(&mut self.settings.overlay_widgets, "Widgets Overlay")
                                .changed()
                            {
                                changed = true;
                            }
                        });

                        if meta.is_some_and(|m| m.is_game) {
                            ui.label(
                                egui::RichText::new(
                                    "Game controls: Arrows/WASD move • Space action/drop/fire • R restart",
                                )
                                .small()
                                .color(egui::Color32::from_rgb(108, 225, 165)),
                            );
                        }

                        if changed {
                            self.sync_desktop_if_running();
                            let _ = self.settings.save();
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new("Apply to Desktop")
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(egui::Color32::from_rgb(214, 65, 65))
                                    .min_size(egui::vec2(150.0, 32.0)),
                                )
                                .clicked()
                            {
                                self.apply_to_desktop();
                            }
                            if ui
                                .add(
                                    egui::Button::new("Save Defaults")
                                        .min_size(egui::vec2(110.0, 32.0)),
                                )
                                .clicked()
                            {
                                self.save_settings();
                            }
                        });
                    });
                });
            });

        ui.add_space(6.0);

        // Search + count bar
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Search:").strong());
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("matrix, torus, sakura, clock...")
                    .desired_width(260.0),
            );
            if !self.search.is_empty() && ui.button("Clear").clicked() {
                self.search.clear();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} built-in wallpapers", ALL_WALLPAPERS.len()))
                        .weak(),
                );
            });
        });

        // Category pills
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.category_filter.is_none(), "All")
                .clicked()
            {
                self.category_filter = None;
            }
            for &cat in Category::ALL {
                if ui
                    .selectable_label(self.category_filter == Some(cat), format!("{cat:?}"))
                    .clicked()
                {
                    self.category_filter = Some(cat);
                }
            }
        });
        ui.separator();

        // Properly aligned multi-column Grid (NO stair-stepping!)
        let query = self.search.trim().to_ascii_lowercase();
        let filtered: Vec<_> = ALL_WALLPAPERS
            .iter()
            .filter(|w| self.category_filter.is_none_or(|c| w.category == c))
            .filter(|w| {
                query.is_empty()
                    || w.id.contains(&query)
                    || w.name.to_ascii_lowercase().contains(&query)
            })
            .collect();

        let avail = ui.available_width();
        let cols = ((avail / 220.0).floor() as usize).clamp(2, 5);
        let spacing = 10.0_f32;
        let card_w = ((avail - spacing * (cols as f32)) / cols as f32).max(170.0);
        let thumb_h = (card_w * 0.56).clamp(92.0, 132.0);
        let mut next_hovered: Option<String> = None;
        let mut needs_more_thumbs = false;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("wallpaper_grid")
                    .num_columns(cols)
                    .spacing([spacing, spacing])
                    .show(ui, |ui| {
                        for (i, wp) in filtered.iter().enumerate() {
                            let is_active = self.settings.wallpaper == wp.id;
                            let is_hovered = self.hovered_card.as_deref() == Some(wp.id)
                                && !self.settings.paused;
                            let thumb = self.get_or_render_thumb(ctx, wp.id, is_hovered);
                            if thumb.is_none() {
                                needs_more_thumbs = true;
                            }
                            let border = if is_active {
                                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(255, 92, 92))
                            } else if is_hovered {
                                egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(108, 200, 255))
                            } else {
                                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(44, 52, 70))
                            };
                            let card_resp = egui::Frame::new()
                                .fill(egui::Color32::from_rgb(24, 29, 41))
                                .stroke(border)
                                .corner_radius(8)
                                .inner_margin(8.0)
                                .show(ui, |ui| {
                                    ui.set_width(card_w - 18.0);
                                    ui.vertical(|ui| {
                                        let img_w = card_w - 18.0;
                                        if let Some(tex) = thumb {
                                            let img_resp = ui.add(
                                                egui::Image::new((
                                                    tex.id(),
                                                    egui::vec2(img_w, thumb_h),
                                                ))
                                                .corner_radius(4)
                                                .sense(egui::Sense::click()),
                                            );
                                            if img_resp.clicked() {
                                                self.select_wallpaper(wp.id, false);
                                            }
                                            if img_resp.hovered() {
                                                next_hovered = Some(wp.id.to_string());
                                            }
                                        } else {
                                            let (rect, _) = ui.allocate_exact_size(
                                                egui::vec2(img_w, thumb_h),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                rect,
                                                4.0,
                                                egui::Color32::from_rgb(14, 17, 25),
                                            );
                                        }
                                        ui.add_space(2.0);
                                        ui.add(
                                            egui::Label::new(egui::RichText::new(wp.name).strong())
                                                .truncate(),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(wp.id).small().weak(),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let btn = if is_active {
                                                        egui::Button::new(
                                                            egui::RichText::new("Live")
                                                                .small()
                                                                .color(egui::Color32::WHITE),
                                                        )
                                                        .fill(egui::Color32::from_rgb(214, 65, 65))
                                                    } else {
                                                        egui::Button::new(
                                                            egui::RichText::new("Apply").small(),
                                                        )
                                                    };
                                                    if ui.add(btn).clicked() {
                                                        self.select_wallpaper(wp.id, true);
                                                    }
                                                },
                                            );
                                        });
                                    });
                                });
                            if card_resp.response.hovered() {
                                next_hovered = Some(wp.id.to_string());
                            }
                            if (i + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        self.hovered_card = next_hovered;
        if needs_more_thumbs {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn render_editor_tab(&mut self, ui: &mut egui::Ui) {
        let preview_w = (ui.available_width() - 24.0).clamp(480.0, 920.0);
        self.render_live_preview_box(ui, preview_w, 340.0);
        ui.separator();

        ui.horizontal_wrapped(|ui| {
            ui.label("Templates:");
            for (name, doc) in LayoutDoc::templates() {
                if ui.button(name).clicked() {
                    self.engine.layout = doc;
                    self.selected_tile = Some(0);
                    self.sync_desktop_if_running();
                }
            }
            if ui.button("Export .asciilive").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("AsciiLive Layout", &["asciilive", "json"])
                    .set_file_name("layout.asciilive")
                    .save_file()
                {
                    let env = LayoutEnvelope::from_layout("Custom Layout", &self.engine.layout);
                    match env
                        .to_json_pretty()
                        .and_then(|j| std::fs::write(&path, j).map_err(|e| e.to_string()))
                    {
                        Ok(()) => self.toast("Exported .asciilive layout"),
                        Err(e) => self.toast(format!("Export error: {e}")),
                    }
                }
            }
            if ui.button("Import .asciilive").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("AsciiLive Layout", &["asciilive", "json"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path).map(|s| LayoutEnvelope::parse_json(&s)) {
                        Ok(Ok(env)) => {
                            self.engine.layout = env.layout;
                            self.selected_tile = Some(0);
                            self.sync_desktop_if_running();
                            self.toast("Imported layout");
                        }
                        Ok(Err(e)) => self.toast(e),
                        Err(e) => self.toast(format!("Read error: {e}")),
                    }
                }
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("BG Style:");
            for st in [
                "sterne", "verlauf", "punkte", "regen", "wellen", "matrix", "leer",
            ] {
                if ui
                    .selectable_label(self.engine.layout.bg.style == st, st)
                    .clicked()
                {
                    self.engine.layout.bg.style = st.into();
                    self.sync_desktop_if_running();
                }
            }
            ui.label("Dim:");
            if ui
                .add(egui::Slider::new(&mut self.engine.layout.bg.dim, 0.1..=1.0))
                .changed()
            {
                self.sync_desktop_if_running();
            }
            ui.label("C1:");
            if color_hex_picker(ui, &mut self.engine.layout.bg.color1) {
                self.sync_desktop_if_running();
            }
            ui.label("C2:");
            if color_hex_picker(ui, &mut self.engine.layout.bg.color2) {
                self.sync_desktop_if_running();
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Add Tile:");
            for &tt in TileType::ALL {
                if ui.button(tt.display_name()).clicked() {
                    let id = format!("t_{}", self.engine.layout.tiles.len() + 1);
                    self.engine
                        .layout
                        .tiles
                        .push(TileSpec::new(id, tt, 0.5, 0.5));
                    self.selected_tile = Some(self.engine.layout.tiles.len() - 1);
                    self.sync_desktop_if_running();
                }
            }
        });

        ui.separator();
        let mut to_remove = None;
        let mut tile_changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Tiles:");
            for (idx, tile) in self.engine.layout.tiles.iter().enumerate() {
                if ui
                    .selectable_label(
                        self.selected_tile == Some(idx),
                        format!("{} ({})", tile.tile_type.display_name(), tile.id),
                    )
                    .clicked()
                {
                    self.selected_tile = Some(idx);
                }
            }
        });

        if let Some(idx) = self.selected_tile {
            if let Some(tile) = self.engine.layout.tiles.get_mut(idx) {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(20, 25, 36))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgb(44, 52, 70),
                    ))
                    .corner_radius(8)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} ({})",
                                    tile.tile_type.display_name(),
                                    tile.id
                                ))
                                .strong(),
                            );
                            ui.label("Color:");
                            if color_hex_picker(ui, &mut tile.color) {
                                tile_changed = true;
                            }
                            ui.label("Accent:");
                            if color_hex_picker(ui, &mut tile.accent) {
                                tile_changed = true;
                            }
                            ui.label("Frame:");
                            egui::ComboBox::from_id_salt(format!("frame_{idx}"))
                                .selected_text(&tile.frame)
                                .show_ui(ui, |ui| {
                                    for f in ["none", "panel", "line", "round", "double", "ascii"] {
                                        if ui
                                            .selectable_value(&mut tile.frame, f.into(), f)
                                            .changed()
                                        {
                                            tile_changed = true;
                                        }
                                    }
                                });
                            ui.label("Align:");
                            egui::ComboBox::from_id_salt(format!("align_{idx}"))
                                .selected_text(&tile.align)
                                .show_ui(ui, |ui| {
                                    for a in ["left", "center", "right"] {
                                        if ui
                                            .selectable_value(&mut tile.align, a.into(), a)
                                            .changed()
                                        {
                                            tile_changed = true;
                                        }
                                    }
                                });
                            ui.label("Text:");
                            egui::ComboBox::from_id_salt(format!("tstyle_{idx}"))
                                .selected_text(&tile.text_style)
                                .show_ui(ui, |ui| {
                                    for ts in
                                        ["normal", "spaced", "upper", "big", "bigbold", "bigserif"]
                                    {
                                        if ui
                                            .selectable_value(&mut tile.text_style, ts.into(), ts)
                                            .changed()
                                        {
                                            tile_changed = true;
                                        }
                                    }
                                });
                            if ui.button("Delete Tile").clicked() {
                                to_remove = Some(idx);
                            }
                        });

                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add(egui::Slider::new(&mut tile.size, 0.5..=2.5).text("Size"))
                                .changed()
                            {
                                tile_changed = true;
                            }
                            if ui
                                .add(egui::Slider::new(&mut tile.x, 0.05..=0.95).prefix("x:"))
                                .changed()
                            {
                                tile_changed = true;
                            }
                            if ui
                                .add(egui::Slider::new(&mut tile.y, 0.05..=0.95).prefix("y:"))
                                .changed()
                            {
                                tile_changed = true;
                            }
                        });

                        if edit_tile_specific_fields(ui, tile) {
                            tile_changed = true;
                        }
                    });
            }
        }
        if let Some(idx) = to_remove {
            self.engine.layout.tiles.remove(idx);
            self.selected_tile = if self.engine.layout.tiles.is_empty() {
                None
            } else {
                Some(idx.min(self.engine.layout.tiles.len() - 1))
            };
            tile_changed = true;
        }
        if tile_changed {
            self.sync_desktop_if_running();
        }
        ui.horizontal(|ui| {
            if ui
                .checkbox(
                    &mut self.settings.overlay_widgets,
                    "Show widgets on ANY wallpaper",
                )
                .changed()
            {
                self.sync_desktop_if_running();
                let _ = self.settings.save();
            }
            if ui.button("Save Layout").clicked() {
                self.save_settings();
            }
            if ui.button("Reset Layout").clicked() {
                self.engine.layout = LayoutDoc::default_layout();
                self.selected_tile = Some(0);
                self.sync_desktop_if_running();
                self.toast("Layout reset to default");
            }
            if ui.button("Apply kacheln to Desktop").clicked() {
                self.select_wallpaper("kacheln", true);
            }
        });
    }

    fn render_schedule_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Playlist");
        let mut pl_enabled = self.settings.playlist.enabled;
        if ui
            .checkbox(&mut pl_enabled, "Enable Playlist Rotation")
            .changed()
        {
            self.settings.set_playlist_enabled(pl_enabled);
        }
        ui.horizontal(|ui| {
            ui.label("Interval (min):");
            ui.add(
                egui::DragValue::new(&mut self.settings.playlist.interval_minutes).range(1..=1440),
            );
            ui.checkbox(&mut self.settings.playlist.shuffle, "Shuffle");
            if ui.button("Add Current Wallpaper").clicked()
                && !self
                    .settings
                    .playlist
                    .items
                    .contains(&self.settings.wallpaper)
            {
                self.settings
                    .playlist
                    .items
                    .push(self.settings.wallpaper.clone());
            }
        });
        for (i, item) in self.settings.playlist.items.clone().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{}. {item}", i + 1));
                if ui.button("Remove").clicked() {
                    self.settings.playlist.items.remove(i);
                }
            });
        }

        ui.separator();
        ui.heading("Day / Night Schedule");
        let mut dn_enabled = self.settings.day_night.enabled;
        if ui
            .checkbox(&mut dn_enabled, "Enable Day / Night Switching")
            .changed()
        {
            self.settings.set_day_night_enabled(dn_enabled);
        }
        ui.horizontal(|ui| {
            ui.label("Day Start:");
            ui.text_edit_singleline(&mut self.settings.day_night.day_start);
            ui.label("Night Start:");
            ui.text_edit_singleline(&mut self.settings.day_night.night_start);
        });
        ui.horizontal(|ui| {
            ui.label("Day Wallpaper:");
            ui.text_edit_singleline(&mut self.settings.day_night.day_wallpaper);
            ui.label("Night Wallpaper:");
            ui.text_edit_singleline(&mut self.settings.day_night.night_wallpaper);
        });
        if ui.button("Save Schedule").clicked() {
            self.save_settings();
        }
    }

    fn render_community_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Community Gallery");
        ui.label(format!(
            "Static index URL: {DEFAULT_COMMUNITY_INDEX_URL} (fetched only on demand)."
        ));
        if ui.button("Check Schema").clicked() {
            let sample = r#"{"version":1,"updated":"2026-12-29","items":[]}"#;
            match parse_community_index(sample) {
                Ok(idx) => {
                    self.community_status = format!("Schema ready ({} items).", idx.items.len());
                    self.community_index = Some(idx);
                }
                Err(e) => self.community_status = e,
            }
        }
        ui.label(&self.community_status);
        ui.separator();
        if let Some(idx) = &self.community_index {
            for entry in &idx.items {
                ui.group(|ui| {
                    ui.label(egui::RichText::new(&entry.name).strong());
                    ui.label(
                        egui::RichText::new(format!("id: {} • author: {}", entry.id, entry.author))
                            .small()
                            .weak(),
                    );
                });
            }
        }
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Appearance & Renderer");
            ui.horizontal(|ui| {
                ui.label("Character Look:");
                egui::ComboBox::from_id_salt("look_cb")
                    .selected_text(self.settings.char_look.display_name())
                    .show_ui(ui, |ui| {
                        for &look in CharLook::ALL {
                            ui.selectable_value(
                                &mut self.settings.char_look,
                                look,
                                look.display_name(),
                            );
                        }
                    });

                ui.label("Color Theme:");
                let cur_theme_id = self.settings.color_theme.id();
                egui::ComboBox::from_id_salt("theme_cb")
                    .selected_text(if cur_theme_id.is_empty() {
                        "Original"
                    } else {
                        cur_theme_id.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for &(id, label, _) in ColorTheme::PRESETS {
                            let t = ColorTheme::from_str_id(id);
                            ui.selectable_value(&mut self.settings.color_theme, t, label);
                        }
                    });
            });

            ui.horizontal(|ui| {
                ui.label("FPS Profile:");
                for p in ["saver", "balanced", "smooth", "max", "custom"] {
                    ui.selectable_value(&mut self.settings.fps_profile, p.into(), p);
                }
                if self.settings.fps_profile == "custom" {
                    ui.add(
                        egui::Slider::new(&mut self.settings.custom_fps, 1..=144).suffix(" FPS"),
                    );
                } else {
                    ui.label(format!("({} FPS)", self.settings.target_fps()));
                }
            });

            ui.add(egui::Slider::new(&mut self.settings.font_size, 8.0..=32.0).text("Font Size"));
            ui.add(egui::Slider::new(&mut self.settings.speed, 0.2..=3.0).text("Animation Speed"));
            ui.add(egui::Slider::new(&mut self.settings.post_effects.glow, 0.0..=1.0).text("Glow"));
            ui.add(
                egui::Slider::new(&mut self.settings.post_effects.scan, 0.0..=1.0)
                    .text("Scanlines"),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.post_effects.curve, 0.0..=1.0)
                    .text("CRT Curvature"),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.post_effects.chroma, 0.0..=1.0)
                    .text("Chromatic Aberration"),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.post_effects.vignette, 0.0..=1.0)
                    .text("Vignette"),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.post_effects.grain, 0.0..=1.0)
                    .text("Film Grain"),
            );
            ui.add(
                egui::Slider::new(&mut self.settings.post_effects.glitch, 0.0..=1.0).text("Glitch"),
            );

            ui.horizontal(|ui| {
                ui.label("Desktop Pet:");
                for (kind, name) in [
                    (PetKind::None, "None"),
                    (PetKind::Cat, "Cat"),
                    (PetKind::Goldfish, "Goldfish"),
                ] {
                    ui.selectable_value(&mut self.settings.pet, kind, name);
                }
                ui.label("Language:");
                egui::ComboBox::from_id_salt("lang_cb")
                    .selected_text(self.lang().native_name())
                    .show_ui(ui, |ui| {
                        for &l in Lang::ALL {
                            ui.selectable_value(
                                &mut self.settings.language,
                                l.code().into(),
                                l.native_name(),
                            );
                        }
                    });
            });

            ui.separator();
            ui.heading("Windows Integration");
            ui.horizontal(|ui| {
                ui.label("Embed Mode:");
                for m in [
                    EmbedMode::Auto,
                    EmbedMode::Classic,
                    EmbedMode::Raised,
                    EmbedMode::RaisedLayered,
                    EmbedMode::Window,
                ] {
                    ui.selectable_value(
                        &mut self.settings.embed_mode,
                        m.id().into(),
                        format!("{m:?}"),
                    );
                }
            });
            ui.checkbox(
                &mut self.settings.pause_on_fullscreen,
                "Pause on fullscreen app",
            );
            ui.checkbox(
                &mut self.settings.pause_when_covered,
                "Pause when desktop covered (≥96%)",
            );
            ui.checkbox(&mut self.settings.pause_on_battery, "Pause on battery");
            ui.checkbox(&mut self.settings.span, "Span across all monitors");
            ui.checkbox(
                &mut self.settings.auto_restore_desktop,
                "Restore desktop wallpaper on launch",
            );
            if ui
                .checkbox(&mut self.autostart_enabled, "Start with Windows")
                .changed()
            {
                let exe =
                    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("haemoascii.exe"));
                let _ = Autostart::set_enabled(self.autostart_enabled, &exe.to_string_lossy());
            }

            let mons = enumerate_monitors();
            let vs = virtual_screen();
            ui.label(format!(
                "Monitors detected: {} (virtual {}x{})",
                mons.len(),
                vs.width(),
                vs.height()
            ));

            ui.separator();
            ui.heading("Performance & Updates");
            let p = self.perf.sample();
            ui.label(format!(
                "App Working Set: {:.1} MB | Private: {:.1} MB | App CPU: {:.1}% | System RAM: {:.1}% | System CPU: {:.1}%",
                p.working_set_mb, p.private_mb, p.cpu_pct, self.live.system.ram_pct, self.live.system.cpu_pct
            ));
            ui.horizontal(|ui| {
                if ui.button("Save Settings").clicked() {
                    self.save_settings();
                }
                if ui.button("Check for Updates").clicked() {
                    match check_latest_release(env!("CARGO_PKG_VERSION")) {
                        Ok(info) => {
                            if info.is_newer {
                                self.update_status = format!("Update available: {}", info.version);
                            } else {
                                self.update_status = "You are on the latest version.".into();
                            }
                            self.update_info = Some(info);
                        }
                        Err(e) => self.update_status = format!("Update check unavailable: {e}"),
                    }
                }
                if !self.update_status.is_empty() {
                    ui.label(&self.update_status);
                }
            });
        });
    }
}

impl eframe::App for HaemoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Intercept window close button -> release caches, trim RAM, and hide to tray.
        if !self.is_screensaver
            && !self.allow_exit
            && ctx.input(|i| i.viewport().close_requested())
            && self.tray.is_some()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.hidden_in_tray = true;
            self.thumb_cache.clear();
            self.preview_tex = None;
            self.rast.rgba.clear();
            self.rast.rgba.shrink_to_fit();
            self.thumb_rast.rgba.clear();
            self.thumb_rast.rgba.shrink_to_fit();
            trim_working_set();
        }

        if self.tray_exit_flag.swap(false, Ordering::SeqCst) {
            self.allow_exit = true;
            self.stop_desktop();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.tray_restore_flag.swap(false, Ordering::SeqCst) {
            self.hidden_in_tray = false;
            if self.gallery_hwnd != 0 {
                show_and_focus_window(self.gallery_hwnd);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.tray_pause_flag.swap(false, Ordering::SeqCst) {
            self.settings.paused = !self.settings.paused;
            self.sync_desktop_if_running();
        }
        if self.tray_next_flag.swap(false, Ordering::SeqCst) {
            self.step_playlist(1);
        }

        self.poll_live_data();

        // While hidden in tray, skip UI preview rendering so idle CPU & RAM stay minimal.
        if self.hidden_in_tray {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }

        // Keyboard QoL shortcuts inside the app window.
        let (save_sc, tab_sc, clear_esc) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let save = ctrl && i.key_pressed(egui::Key::S);
            let tab = if ctrl && i.key_pressed(egui::Key::Num1) {
                Some(NavTab::Library)
            } else if ctrl && i.key_pressed(egui::Key::Num2) {
                Some(NavTab::Editor)
            } else if ctrl && i.key_pressed(egui::Key::Num3) {
                Some(NavTab::Schedule)
            } else if ctrl && i.key_pressed(egui::Key::Num4) {
                Some(NavTab::Community)
            } else if ctrl && i.key_pressed(egui::Key::Num5) {
                Some(NavTab::Settings)
            } else {
                None
            };
            let esc = i.key_pressed(egui::Key::Escape);
            (save, tab, esc)
        });
        if save_sc {
            self.save_settings();
        }
        if let Some(t) = tab_sc {
            self.tab = t;
        }
        if clear_esc && self.tab == NavTab::Library && !self.search.is_empty() {
            self.search.clear();
        }

        self.thumb_budget_remaining = 4;
        if !self.settings.paused && self.hovered_card.is_some() {
            self.hover_anim_time +=
                ctx.input(|i| i.stable_dt.clamp(0.0, 0.05)) * self.settings.speed;
        }
        self.update_preview_frame(ctx);

        if self.is_screensaver {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape))
                || (self.start_time.elapsed() > Duration::from_millis(700)
                    && ctx.input(|i| i.pointer.any_click()))
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
                .show(ctx, |ui| {
                    if let Some(tex) = &self.preview_tex {
                        let rect = ui.max_rect();
                        ui.painter().image(
                            tex.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                });
            ctx.request_repaint_after(Duration::from_millis(16));
            return;
        }

        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(198.0)
            .show(ctx, |ui| self.render_sidebar(ui));

        if let Some((msg, when)) = &self.status_toast {
            if when.elapsed() > Duration::from_secs(3) {
                self.status_toast = None;
            } else {
                egui::TopBottomPanel::bottom("toast").show(ctx, |ui| {
                    ui.label(msg);
                });
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            NavTab::Library => self.render_library_tab(ui, ctx),
            NavTab::Editor => self.render_editor_tab(ui),
            NavTab::Schedule => self.render_schedule_tab(ui),
            NavTab::Community => self.render_community_tab(ui),
            NavTab::Settings => self.render_settings_tab(ui),
        });

        let wait_ms = if self.settings.paused {
            250
        } else {
            (1000 / self.settings.target_fps().max(1)).max(16) as u64
        };
        ctx.request_repaint_after(Duration::from_millis(wait_ms));
    }
}

fn color_hex_picker(ui: &mut egui::Ui, hex: &mut String) -> bool {
    let parsed = Rgb::from_hex(hex).unwrap_or(Rgb::WHITE);
    let mut srgb = [parsed.r, parsed.g, parsed.b];
    if ui.color_edit_button_srgb(&mut srgb).changed() {
        *hex = Rgb::new(srgb[0], srgb[1], srgb[2]).to_hex();
        return true;
    }
    false
}

fn edit_tile_extra_str(ui: &mut egui::Ui, tile: &mut TileSpec, key: &str, label: &str) -> bool {
    let mut val = tile.get_str(key, "").to_string();
    ui.label(label);
    if ui
        .add(egui::TextEdit::singleline(&mut val).desired_width(170.0))
        .changed()
    {
        tile.extra.insert(key.into(), val.into());
        return true;
    }
    false
}

fn edit_tile_extra_bool(ui: &mut egui::Ui, tile: &mut TileSpec, key: &str, label: &str) -> bool {
    let mut val = tile.get_bool(key, false);
    if ui.checkbox(&mut val, label).changed() {
        tile.extra.insert(key.into(), val.into());
        return true;
    }
    false
}

fn edit_tile_extra_i64(
    ui: &mut egui::Ui,
    tile: &mut TileSpec,
    key: &str,
    label: &str,
    range: std::ops::RangeInclusive<i64>,
) -> bool {
    let mut val = tile.get_i64(key, *range.start());
    if ui
        .add(egui::Slider::new(&mut val, range).text(label))
        .changed()
    {
        tile.extra.insert(key.into(), val.into());
        return true;
    }
    false
}

fn edit_tile_specific_fields(ui: &mut egui::Ui, tile: &mut TileSpec) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| match tile.tile_type {
        TileType::Clock => {
            changed |= edit_tile_extra_bool(ui, tile, "h24", "24-hour");
            changed |= edit_tile_extra_bool(ui, tile, "seconds", "Seconds");
            let mut st = tile.get_str("style", "block").to_string();
            ui.label("Style:");
            egui::ComboBox::from_id_salt("clock_style")
                .selected_text(&st)
                .show_ui(ui, |ui| {
                    for opt in ["block", "segment", "modern", "bold", "mono", "serif"] {
                        if ui.selectable_value(&mut st, opt.into(), opt).changed() {
                            tile.extra.insert("style".into(), st.clone().into());
                            changed = true;
                        }
                    }
                });
        }
        TileType::Date => {
            let mut fmt = tile.get_str("format", "weekdayDate").to_string();
            ui.label("Format:");
            egui::ComboBox::from_id_salt("date_fmt")
                .selected_text(&fmt)
                .show_ui(ui, |ui| {
                    for opt in ["long", "weekdayDate", "short", "weekday", "month"] {
                        if ui.selectable_value(&mut fmt, opt.into(), opt).changed() {
                            tile.extra.insert("format".into(), fmt.clone().into());
                            changed = true;
                        }
                    }
                });
        }
        TileType::Text => {
            changed |= edit_tile_extra_str(ui, tile, "text", "Text (| = newline):");
        }
        TileType::Notes => {
            changed |= edit_tile_extra_str(ui, tile, "title", "Title:");
            changed |= edit_tile_extra_str(ui, tile, "items", "Items (|):");
            changed |= edit_tile_extra_i64(ui, tile, "width", "Width", 16..=80);
        }
        TileType::Countdown => {
            changed |= edit_tile_extra_str(ui, tile, "label", "Label:");
            changed |= edit_tile_extra_str(ui, tile, "target", "Target (YYYY-MM-DD):");
        }
        TileType::Worldclock => {
            changed |= edit_tile_extra_str(ui, tile, "cities", "Cities (|):");
        }
        TileType::Progress => {
            changed |= edit_tile_extra_str(ui, tile, "show", "Show (day,year):");
            let mut st = tile.get_str("style", "blocks").to_string();
            ui.label("Bar:");
            egui::ComboBox::from_id_salt("prog_style")
                .selected_text(&st)
                .show_ui(ui, |ui| {
                    for opt in ["blocks", "ascii", "dots"] {
                        if ui.selectable_value(&mut st, opt.into(), opt).changed() {
                            tile.extra.insert("style".into(), st.clone().into());
                            changed = true;
                        }
                    }
                });
        }
        TileType::Weather => {
            changed |= edit_tile_extra_bool(ui, tile, "forecast", "Forecast");
            let mut unit = tile.get_str("unit", "c").to_string();
            for u in ["c", "f"] {
                if ui
                    .selectable_label(unit == u, u.to_ascii_uppercase())
                    .clicked()
                {
                    unit = u.into();
                    tile.extra.insert("unit".into(), unit.clone().into());
                    changed = true;
                }
            }
        }
        TileType::Pomodoro => {
            changed |= edit_tile_extra_i64(ui, tile, "work", "Work (m)", 5..=90);
            changed |= edit_tile_extra_i64(ui, tile, "short", "Short (m)", 1..=30);
            changed |= edit_tile_extra_i64(ui, tile, "long", "Long (m)", 5..=60);
            changed |= edit_tile_extra_i64(ui, tile, "rounds", "Rounds", 1..=8);
        }
        TileType::Spectrum => {
            changed |= edit_tile_extra_i64(ui, tile, "bars", "Bars", 8..=64);
            changed |= edit_tile_extra_i64(ui, tile, "height", "Height", 3..=20);
        }
        TileType::Calendar => {
            let mut ws = tile.get_str("weekStart", "mo").to_string();
            ui.label("Week start:");
            for opt in ["mo", "su"] {
                if ui.selectable_label(ws == opt, opt).clicked() {
                    ws = opt.into();
                    tile.extra.insert("weekStart".into(), ws.clone().into());
                    changed = true;
                }
            }
        }
        TileType::Nowplaying => {
            changed |= edit_tile_extra_i64(ui, tile, "width", "Width", 16..=70);
        }
        TileType::System => {
            ui.label(
                egui::RichText::new("Displays live CPU, RAM, disk, and battery.")
                    .small()
                    .weak(),
            );
        }
    });
    changed
}
