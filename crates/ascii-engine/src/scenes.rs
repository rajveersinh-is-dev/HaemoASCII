use crate::catalog::{find_wallpaper, id_hash, SceneKind};
use crate::font::{big_text_width, draw_big_text, BIG_TEXT_HEIGHT};
use crate::grid::CellGrid;
use crate::tiles::{render_layout, TileBox};
use chrono::{Datelike, Local, Timelike};
use haemocore::{fbm2, gradient, hash2, LayoutDoc, LiveData, MouseState, Rgb, Rng};
use std::f32::consts::{PI, TAU};

/// Optional RGB image buffer for photo-based rendering overlays.
#[derive(Debug, Clone)]
pub struct PhotoBuffer {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<Rgb>,
}

/// Core procedural wallpaper animation engine.
#[derive(Debug, Clone)]
pub struct SceneEngine {
    wallpaper_id: String,
    scene_kind: SceneKind,
    seed: u32,
    pub speed: f32,
    pub time: f32,
    pub layout: LayoutDoc,
    pub photo: Option<PhotoBuffer>,
    last_tile_boxes: Vec<TileBox>,
    // Internal simulation states
    life_cols: usize,
    life_rows: usize,
    life_cells: Vec<u8>,
    life_next: Vec<u8>,
    life_accum: f32,
    // Snake game state
    snake_body: Vec<(isize, isize)>,
    snake_food: (isize, isize),
    snake_dir: (isize, isize),
    snake_accum: f32,
    snake_score: usize,
    // Reusable scratch buffer for 3D torus z-buffering (zero per-frame alloc)
    torus_zbuf: Vec<f32>,
}

impl Default for SceneEngine {
    fn default() -> Self {
        Self::new("matrix")
    }
}

impl SceneEngine {
    pub fn new(wallpaper_id: &str) -> Self {
        let mut engine = Self {
            wallpaper_id: String::new(),
            scene_kind: SceneKind::Matrix,
            seed: 1,
            speed: 1.0,
            time: 0.0,
            layout: LayoutDoc::default_layout(),
            photo: None,
            last_tile_boxes: Vec::new(),
            life_cols: 0,
            life_rows: 0,
            life_cells: Vec::new(),
            life_next: Vec::new(),
            life_accum: 0.0,
            snake_body: Vec::new(),
            snake_food: (12, 8),
            snake_dir: (1, 0),
            snake_accum: 0.0,
            snake_score: 0,
            torus_zbuf: Vec::new(),
        };
        engine.set_wallpaper(wallpaper_id);
        engine
    }

    pub fn wallpaper_id(&self) -> &str {
        &self.wallpaper_id
    }

    pub fn scene_kind(&self) -> SceneKind {
        self.scene_kind
    }

    pub fn last_tile_boxes(&self) -> &[TileBox] {
        &self.last_tile_boxes
    }

    pub fn set_wallpaper(&mut self, wallpaper_id: &str) {
        self.wallpaper_id = wallpaper_id.to_string();
        self.seed = id_hash(wallpaper_id);
        self.scene_kind = find_wallpaper(wallpaper_id)
            .map(|m| m.scene_kind)
            .unwrap_or(SceneKind::Plasma);
        self.life_cells.clear();
        self.snake_body.clear();
    }

    pub fn set_layout(&mut self, layout: LayoutDoc) {
        self.layout = layout;
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25) * self.speed.clamp(0.1, 4.0);
        self.time += dt;
        self.life_accum += dt;
        self.snake_accum += dt;
    }

    /// Render the active wallpaper into `grid`.
    pub fn render(&mut self, grid: &mut CellGrid, live: &LiveData, mouse: &MouseState) {
        let t = self.time;
        let s = self.seed;
        let kind = self.scene_kind;

        if kind != SceneKind::Tiles {
            self.last_tile_boxes.clear();
        }

        match kind {
            SceneKind::Tiles => {
                self.last_tile_boxes = render_layout(grid, &self.layout, t, live, mouse);
            }
            SceneKind::Matrix => render_matrix(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Starfield => render_starfield(grid, t, s, mouse),
            SceneKind::Galaxy => render_galaxy(grid, &self.wallpaper_id, t, s),
            SceneKind::BlackHole => render_black_hole(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::RingPlanet => render_ring_planet(grid, &self.wallpaper_id, t, s),
            SceneKind::Hyperspace => render_hyperspace(grid, t, s, mouse),
            SceneKind::Constellations => render_constellations(grid, t, s, mouse),
            SceneKind::Ocean => render_ocean(grid, &self.wallpaper_id, t, s),
            SceneKind::Waterfall => render_waterfall(grid, t, s),
            SceneKind::Aquarium | SceneKind::CoralReef => {
                render_aquarium(grid, &self.wallpaper_id, t, s, mouse)
            }
            SceneKind::Koi => render_koi(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Jellyfish => render_jellyfish(grid, &self.wallpaper_id, t, s),
            SceneKind::Underwater => render_underwater(grid, t, s),
            SceneKind::Landscape => render_landscape(grid, &self.wallpaper_id, t, s),
            SceneKind::Sakura => render_sakura(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Aurora => render_aurora(grid, t, s),
            SceneKind::Desert => render_desert(grid, &self.wallpaper_id, t, s),
            SceneKind::Volcano => render_volcano(grid, &self.wallpaper_id, t, s),
            SceneKind::SnowCabin => render_snow_cabin(grid, t, s),
            SceneKind::Clouds => render_clouds(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::TimeOfDay => render_time_of_day(grid, t, s),
            SceneKind::LiveWeather => render_live_weather(grid, live, t, s),
            SceneKind::Seasons => render_seasons(grid, t, s),
            SceneKind::Fire => render_fire(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Fireworks => render_fireworks(grid, t, s, mouse),
            SceneKind::Thunderstorm => render_thunderstorm(grid, t, s),
            SceneKind::Phoenix => render_phoenix(grid, t, s),
            SceneKind::Dragon => render_dragon(grid, &self.wallpaper_id, t, s),
            SceneKind::Plasma => render_plasma(grid, t, s, mouse),
            SceneKind::LavaLamp => render_lava_lamp(grid, t, s, mouse),
            SceneKind::Kaleidoscope => render_kaleidoscope(grid, t, s, mouse),
            SceneKind::LiquidMetal => render_liquid_metal(grid, t, s, mouse),
            SceneKind::MagneticField => render_magnetic_field(grid, t, s, mouse),
            SceneKind::Torus => render_torus(grid, t, mouse, &mut self.torus_zbuf),
            SceneKind::Gravity => render_gravity(grid, t, s, mouse),
            SceneKind::Ink => render_ink(grid, t, s, mouse),
            SceneKind::Life => self.render_life(grid, mouse),
            SceneKind::Swarm => render_swarm(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Creature => render_creature(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Synthwave => render_synthwave(grid, t, s),
            SceneKind::Cyberpunk | SceneKind::NeonCity => {
                render_cyberpunk(grid, &self.wallpaper_id, t, s, mouse)
            }
            SceneKind::Train => render_train(grid, &self.wallpaper_id, t, s),
            SceneKind::Lighthouse => render_lighthouse(grid, &self.wallpaper_id, t, s),
            SceneKind::RainWindow => render_rain_window(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::Terminal
            | SceneKind::CodeEditor
            | SceneKind::Boot
            | SceneKind::Processes => {
                render_terminal_family(grid, kind, &self.wallpaper_id, t, s, live)
            }
            SceneKind::Network => render_network(grid, t, s, mouse),
            SceneKind::Clock => render_clock(grid, t),
            SceneKind::Clockwork => render_clockwork(grid, t),
            SceneKind::Quotes => render_quotes(grid, t, s),
            SceneKind::Lettering => render_lettering(grid, t),
            SceneKind::Benchmark => render_benchmark(grid, t, live),
            SceneKind::Drawing => render_drawing(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::AudioViz => render_audio_viz(grid, live, t, mouse),
            SceneKind::GameSnake => self.render_game_snake(grid, mouse),
            SceneKind::GameBlocks => render_game_blocks(grid, t, s, mouse),
            SceneKind::GameTower => render_game_tower(grid, t, s, mouse),
            SceneKind::GameMaze => render_game_maze(grid, t, s, mouse),
            SceneKind::GameStarfighter => render_game_starfighter(grid, t, s, mouse),
            SceneKind::Festive => render_festive(grid, &self.wallpaper_id, t, s, mouse),
            SceneKind::CozyScene => render_cozy(grid, &self.wallpaper_id, t, s),
        }
    }

    fn render_life(&mut self, grid: &mut CellGrid, mouse: &MouseState) {
        let cols = grid.cols.max(8);
        let rows = grid.rows.max(6);
        if self.life_cols != cols || self.life_rows != rows || self.life_cells.len() != cols * rows
        {
            self.life_cols = cols;
            self.life_rows = rows;
            let len = cols * rows;
            self.life_cells = vec![0; len];
            self.life_next = vec![0; len];
            let mut rng = Rng::new(self.seed.wrapping_add(1337));
            for c in &mut self.life_cells {
                *c = if rng.next_f32() > 0.72 { 1 } else { 0 };
            }
        }

        if mouse.inside {
            let mx = (mouse.x * cols as f32).clamp(1.0, (cols - 2) as f32) as usize;
            let my = (mouse.y * rows as f32).clamp(1.0, (rows - 2) as f32) as usize;
            for dy in 0..=1 {
                for dx in 0..=1 {
                    self.life_cells[(my + dy) * cols + (mx + dx)] = 1;
                }
            }
        }

        if self.life_accum >= 0.11 {
            self.life_accum = 0.0;
            let mut alive_total = 0usize;
            for y in 0..rows {
                for x in 0..cols {
                    let mut n = 0u8;
                    for dy in -1isize..=1 {
                        for dx in -1isize..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = (x as isize + dx).rem_euclid(cols as isize) as usize;
                            let ny = (y as isize + dy).rem_euclid(rows as isize) as usize;
                            n += (self.life_cells[ny * cols + nx] > 0) as u8;
                        }
                    }
                    let cur = self.life_cells[y * cols + x];
                    let next = if cur > 0 {
                        if n == 2 || n == 3 {
                            cur.saturating_add(1).min(12)
                        } else {
                            0
                        }
                    } else if n == 3 {
                        1
                    } else {
                        0
                    };
                    self.life_next[y * cols + x] = next;
                    if next > 0 {
                        alive_total += 1;
                    }
                }
            }
            std::mem::swap(&mut self.life_cells, &mut self.life_next);
            if alive_total < cols * rows / 25 {
                let mut rng = Rng::new(self.seed.wrapping_add((self.time * 100.0) as u32));
                for c in &mut self.life_cells {
                    if rng.next_f32() > 0.78 {
                        *c = 1;
                    }
                }
            }
        }

        grid.clear(Rgb::new(5, 10, 14));
        let pal = [
            Rgb::new(35, 180, 120),
            Rgb::new(80, 240, 160),
            Rgb::new(220, 255, 210),
        ];
        for y in 0..rows {
            for x in 0..cols {
                let age = self.life_cells[y * cols + x];
                if age > 0 {
                    let frac = (age as f32 / 12.0).clamp(0.0, 1.0);
                    let ch = if age == 1 {
                        b'*'
                    } else if age < 4 {
                        b'#'
                    } else {
                        b'O'
                    };
                    grid.set(x, y, ch, gradient(&pal, frac));
                }
            }
        }
    }

    fn render_game_snake(&mut self, grid: &mut CellGrid, mouse: &MouseState) {
        let cols = grid.cols.max(16);
        let rows = grid.rows.max(10);
        if self.snake_body.is_empty() {
            let cx = cols as isize / 2;
            let cy = rows as isize / 2;
            self.snake_body = vec![(cx, cy), (cx - 1, cy), (cx - 2, cy), (cx - 3, cy)];
            self.snake_food = ((cols * 3 / 4) as isize, (rows / 3) as isize);
            self.snake_dir = (1, 0);
            self.snake_score = 0;
        }

        if self.snake_accum >= 0.085 {
            self.snake_accum = 0.0;
            let head = self.snake_body[0];
            let target = if mouse.inside {
                (
                    (mouse.x * cols as f32).clamp(2.0, (cols - 3) as f32) as isize,
                    (mouse.y * rows as f32).clamp(2.0, (rows - 3) as f32) as isize,
                )
            } else {
                self.snake_food
            };

            let dx = target.0 - head.0;
            let dy = target.1 - head.1;
            let preferred = if dx.abs() >= dy.abs() {
                (dx.signum().max(-1), 0)
            } else {
                (0, dy.signum().max(-1))
            };
            if preferred != (0, 0) && preferred != (-self.snake_dir.0, -self.snake_dir.1) {
                self.snake_dir = preferred;
            }

            let mut nx = head.0 + self.snake_dir.0;
            let mut ny = head.1 + self.snake_dir.1;
            if nx <= 1 {
                nx = cols as isize - 2;
            }
            if nx >= cols as isize - 1 {
                nx = 2;
            }
            if ny <= 1 {
                ny = rows as isize - 2;
            }
            if ny >= rows as isize - 1 {
                ny = 2;
            }

            self.snake_body.insert(0, (nx, ny));
            if (nx - self.snake_food.0).abs() <= 1 && (ny - self.snake_food.1).abs() <= 1 {
                self.snake_score += 10;
                let mut rng = Rng::new(self.seed.wrapping_add(self.snake_score as u32 * 97 + 13));
                self.snake_food = (
                    rng.range_usize(3, cols.saturating_sub(3).max(4)) as isize,
                    rng.range_usize(3, rows.saturating_sub(3).max(4)) as isize,
                );
                if self.snake_body.len() > 28 {
                    self.snake_body.pop();
                }
            } else {
                self.snake_body.pop();
            }
        }

        grid.clear(Rgb::new(5, 12, 9));
        grid.draw_box(0, 0, cols, rows, "round", Rgb::new(40, 140, 90), None);
        grid.put_str(
            2,
            0,
            &format!(" SNAKE  SCORE: {} ", self.snake_score),
            Rgb::new(140, 255, 175),
        );
        grid.set_i(
            self.snake_food.0,
            self.snake_food.1,
            b'@',
            Rgb::new(255, 95, 110),
        );
        for (idx, &(sx, sy)) in self.snake_body.iter().enumerate() {
            let frac = 1.0 - (idx as f32 / self.snake_body.len().max(1) as f32);
            let ch = if idx == 0 { b'O' } else { b'#' };
            grid.set_i(
                sx,
                sy,
                ch,
                Rgb::new(40, 180, 95).lerp(Rgb::new(180, 255, 150), frac),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Shared Atmospheric Drawing Helpers (zero heap allocation)
// ---------------------------------------------------------------------------

/// Multi-magnitude twinkling starfield with optional shooting stars.
fn draw_stars_and_meteors(
    grid: &mut CellGrid,
    y_max: usize,
    t: f32,
    seed: u32,
    density: f32,
    with_meteors: bool,
) {
    let cols = grid.cols;
    let y_lim = y_max.min(grid.rows);
    if cols == 0 || y_lim == 0 {
        return;
    }
    let threshold = (1.0 - density).clamp(0.9, 0.999);
    let star_palette = [
        Rgb::new(190, 215, 255),
        Rgb::new(235, 240, 255),
        Rgb::new(255, 238, 200),
        Rgb::new(175, 225, 255),
    ];

    for y in 0..y_lim {
        let sky_fade = 1.0 - (y as f32 / y_lim.max(1) as f32) * 0.45;
        for x in 0..cols {
            let h = hash2(x as i32, y as i32, seed);
            if h > threshold {
                let mag = ((h - threshold) / (1.0 - threshold).max(0.0001)).clamp(0.0, 1.0);
                let phase = hash2(x as i32 + 13, y as i32 + 37, seed) * TAU;
                let tw_spd = 1.4 + mag * 3.0;
                let tw = 0.58 + 0.42 * (t * tw_spd + phase).sin();
                let ch = if mag > 0.88 && tw > 0.72 {
                    b'*'
                } else if mag > 0.62 && tw > 0.65 {
                    b'+'
                } else if mag > 0.35 {
                    b'.'
                } else {
                    b'\''
                };
                let cidx = ((h * 1000.0) as usize) % star_palette.len();
                let bright = (0.35 + mag * 0.65) * tw * sky_fade;
                grid.set(x, y, ch, star_palette[cidx].shade(bright.clamp(0.15, 1.0)));
            }
        }
    }

    if with_meteors && cols > 16 && y_lim > 6 {
        let cycle = t * 0.22;
        let idx = cycle.floor() as i32;
        let frac = cycle.fract();
        if frac < 0.36 {
            let p = frac / 0.36;
            let sx = hash2(idx, 11, seed.wrapping_add(71)) * cols as f32 * 0.75 + cols as f32 * 0.1;
            let sy = hash2(idx, 23, seed.wrapping_add(71)) * y_lim as f32 * 0.38 + 1.0;
            let dir_x = if hash2(idx, 31, seed) > 0.5 {
                1.0
            } else {
                -1.0
            };
            let head_x = sx + dir_x * p * 22.0;
            let head_y = sy + p * 8.0;
            let tail_char = if dir_x > 0.0 { b'\\' } else { b'/' };
            for k in 0..8 {
                let fk = k as f32;
                let tx = (head_x - dir_x * fk * 1.4).round() as isize;
                let ty = (head_y - fk * 0.5).round() as isize;
                if ty >= 0 && (ty as usize) < y_lim {
                    let fade = (1.0 - fk / 8.0) * (1.0 - p * 0.65);
                    let ch = if k == 0 {
                        b'*'
                    } else if k < 3 {
                        tail_char
                    } else {
                        b'.'
                    };
                    let col = if k == 0 {
                        Rgb::WHITE
                    } else {
                        Rgb::new(165, 220, 255).shade(fade)
                    };
                    grid.set_i(tx, ty, ch, col);
                }
            }
        }
    }
}

/// Draw a glowing moon (full or crescent) with soft radial atmospheric halo.
fn draw_moon(grid: &mut CellGrid, cx: f32, cy: f32, r: f32, crescent: bool, tint: Rgb) {
    let cols = grid.cols as isize;
    let rows = grid.rows as isize;
    let halo_r = r * 2.4;
    let min_x = (cx - halo_r * 2.0).floor().max(0.0) as isize;
    let max_x = (cx + halo_r * 2.0).ceil().min((cols - 1).max(0) as f32) as isize;
    let min_y = (cy - halo_r).floor().max(0.0) as isize;
    let max_y = (cy + halo_r).ceil().min((rows - 1).max(0) as f32) as isize;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = (x as f32 - cx) * 0.52;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= r {
                if crescent {
                    let sdx = dx - r * 0.42;
                    let sdy = dy + r * 0.12;
                    let sd = (sdx * sdx + sdy * sdy).sqrt();
                    if sd < r * 0.88 {
                        continue;
                    }
                }
                let nx = dx / r.max(0.5);
                let ny = dy / r.max(0.5);
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let shade = (0.55 + nz * 0.45 - nx * 0.12).clamp(0.35, 1.0);
                let ch = if shade > 0.85 {
                    b'@'
                } else if shade > 0.65 {
                    b'O'
                } else {
                    b'o'
                };
                grid.set(x as usize, y as usize, ch, tint.shade(shade));
            } else if d <= halo_r {
                let f = (1.0 - (d - r) / (halo_r - r).max(0.5)).clamp(0.0, 1.0);
                let halo_a = f * f * 0.45;
                if halo_a > 0.08 {
                    let ch = if f > 0.55 { b':' } else { b'.' };
                    grid.blend_set(x as usize, y as usize, ch, tint, halo_a);
                }
            }
        }
    }
}

/// Draw a glowing sun disk with optional horizontal synthwave scanline cutouts.
#[allow(clippy::too_many_arguments)]
fn draw_sun_glow(
    grid: &mut CellGrid,
    cx: f32,
    cy: f32,
    r: f32,
    top_col: Rgb,
    bot_col: Rgb,
    y_max: usize,
    striped: bool,
    t: f32,
) {
    let cols = grid.cols;
    let y_lim = y_max.min(grid.rows);
    let halo_r = r * 2.1;
    for y in 0..y_lim {
        for x in 0..cols {
            let dx = (x as f32 - cx) * 0.52;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            if d <= r {
                let fy = ((y as f32 - (cy - r)) / (r * 2.0).max(1.0)).clamp(0.0, 1.0);
                if striped && fy > 0.42 {
                    let band = ((fy - 0.42) * 14.0 - t * 0.9).fract();
                    let gap = (fy - 0.42) * 0.72;
                    if band < gap {
                        continue;
                    }
                }
                let col = top_col.lerp(bot_col, fy);
                let edge = ((r - d) / 0.9).clamp(0.35, 1.0);
                let ch = if striped {
                    b'='
                } else if edge > 0.8 {
                    b'@'
                } else {
                    b'O'
                };
                grid.set(x, y, ch, col.shade(0.65 + edge * 0.35));
            } else if d <= halo_r {
                let f = (1.0 - (d - r) / (halo_r - r).max(0.5)).clamp(0.0, 1.0);
                let fy = ((y as f32 - (cy - r)) / (r * 2.0).max(1.0)).clamp(0.0, 1.0);
                let glow_col = top_col.lerp(bot_col, fy);
                if f > 0.2 {
                    let ch = if f > 0.65 { b':' } else { b'.' };
                    grid.blend_set(x, y, ch, glow_col, f * f * 0.55);
                }
            }
        }
    }
}

/// Crisp tiered conifer silhouette for alpine & forest horizons.
fn draw_pine_tree(grid: &mut CellGrid, cx: isize, ground_y: isize, height: isize, col: Rgb) {
    if height < 2 {
        return;
    }
    let trunk_h = (height / 5).max(1);
    for ty in 0..trunk_h {
        grid.set_i(cx, ground_y - ty, b'|', col.shade(0.65));
    }
    let crown_h = height - trunk_h;
    for k in 0..crown_h {
        let y = ground_y - trunk_h - k;
        let progress = k as f32 / crown_h.max(1) as f32;
        let tier = ((1.0 - progress) * 2.6 + (k % 2) as f32 * 0.55) as isize;
        if k == crown_h - 1 {
            grid.set_i(cx, y, b'^', col.lerp(Rgb::WHITE, 0.18));
        } else {
            for dx in -tier..=tier {
                let ch = if dx == -tier {
                    b'/'
                } else if dx == tier {
                    b'\\'
                } else if (dx + k) % 2 == 0 {
                    b'#'
                } else {
                    b'^'
                };
                let shade = 0.62 + progress * 0.35 + (if dx < 0 { 0.08 } else { -0.05 });
                grid.set_i(cx + dx, y, ch, col.shade(shade.clamp(0.35, 1.0)));
            }
        }
    }
}

/// Mirror already-rendered rows above `horizon` downward into `horizon..rows`
/// with sinusoidal wave displacement, depth darkening, and shimmering glints.
fn reflect_water(
    grid: &mut CellGrid,
    horizon: usize,
    t: f32,
    seed: u32,
    water_deep: Rgb,
    water_crest: Rgb,
    reflect_strength: f32,
) {
    let cols = grid.cols;
    let rows = grid.rows;
    if horizon == 0 || horizon >= rows || cols == 0 {
        return;
    }
    let water_h = (rows - horizon).max(1) as f32;
    for y in horizon..rows {
        let dy = y - horizon;
        let depth = dy as f32 / water_h;
        let src_y = horizon.saturating_sub(1 + (dy * 3) / 2);
        let ripple_amp = 0.8 + depth * 2.8;
        let ripple_freq = 0.24 - depth * 0.08;
        for x in 0..cols {
            let wave = (x as f32 * ripple_freq + t * (1.8 + depth * 1.4) + dy as f32 * 0.9).sin()
                + 0.45 * (x as f32 * 0.11 - t * 1.2 + dy as f32 * 1.7).cos();
            let shift = (wave * ripple_amp * 0.65).round() as isize;
            let sx = (x as isize + shift).clamp(0, cols.saturating_sub(1) as isize) as usize;
            let src_idx = src_y * cols + sx;
            let dst_idx = y * cols + x;

            let src_ch = grid.chars[src_idx];
            let src_alpha = grid.alpha[src_idx];
            let src_fg = grid.fg[src_idx];

            let base_water = water_deep.lerp(water_crest, (wave * 0.35 + 0.35).clamp(0.0, 1.0));
            let atten = (1.0 - depth * 0.62) * reflect_strength;

            if src_alpha > 0.05 && src_ch != b' ' {
                let refl_fg = base_water.lerp(src_fg, (src_alpha * atten).clamp(0.18, 0.88));
                let shimmer =
                    wave > 0.82 && hash2(x as i32, y as i32 + (t * 4.0) as i32, seed) > 0.45;
                let ch = if shimmer || dy == 0 {
                    b'~'
                } else if wave.abs() > 0.72 {
                    b'-'
                } else if src_ch == b'#' || src_ch == b'@' || src_ch == b'%' {
                    b'='
                } else if src_ch == b'*' || src_ch == b'+' {
                    b'~'
                } else {
                    b':'
                };
                grid.chars[dst_idx] = ch;
                grid.fg[dst_idx] = if shimmer {
                    refl_fg.lerp(Rgb::WHITE, 0.25)
                } else {
                    refl_fg
                };
                grid.alpha[dst_idx] = 0.85;
            } else {
                let crest = (wave * 0.5 + 0.5).clamp(0.0, 1.0);
                let ch = if dy == 0 || crest > 0.84 {
                    b'~'
                } else if crest > 0.58 {
                    b'-'
                } else if crest > 0.32 {
                    b'.'
                } else {
                    b' '
                };
                let fg = base_water.shade(0.42 + crest * 0.48 - depth * 0.12);
                grid.chars[dst_idx] = ch;
                grid.fg[dst_idx] = fg;
                grid.alpha[dst_idx] = if ch == b' ' { 0.0 } else { 0.75 };
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Matrix & Space Families
// ---------------------------------------------------------------------------

fn render_matrix(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let is_neon = id == "neonfall";
    grid.clear(if is_neon {
        Rgb::new(5, 3, 14)
    } else {
        Rgb::new(2, 8, 4)
    });
    let glyphs = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ@#$%&*+-=<>:;?!";
    let cols = grid.cols;
    let rows = grid.rows;
    let mx = mouse.x * cols as f32;
    let my = mouse.y * rows as f32;

    // Layer 1: subtle dim slow background streams for depth
    for x in 0..cols {
        let h = hash2(x as i32 + 101, 53, seed.wrapping_add(7));
        if h < 0.42 {
            continue;
        }
        let speed = 3.2 + h * 5.8;
        let len = 5 + (h * (rows as f32 * 0.42).max(6.0)) as usize;
        let head = ((t * speed + h * rows as f32 * 7.0) as usize) % (rows + len + 6);
        let bg_col = if is_neon {
            let hue = ((x as f32 * 0.06 + t * 0.18).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            Rgb::new(25, 110, 155).lerp(Rgb::new(135, 35, 115), hue)
        } else {
            Rgb::new(16, 105, 42)
        };
        for k in 0..len {
            if head >= k {
                let y = head - k;
                if y < rows {
                    let fade = 1.0 - k as f32 / len as f32;
                    let flicker = if hash2(x as i32, y as i32 + (t * 6.0) as i32, seed) > 0.88 {
                        (t * 17.0) as usize
                    } else {
                        0
                    };
                    let idx = (x * 11 + y * 17 + (h * 43.0) as usize + flicker) % glyphs.len();
                    grid.set(x, y, glyphs[idx], bg_col.shade(0.22 + 0.48 * fade * fade));
                }
            }
        }
    }

    // Layer 2: crisp bright foreground streams with glowing white-mint heads
    for x in 0..cols {
        let h = hash2(x as i32, 17, seed);
        if h < 0.22 {
            continue;
        }
        let speed = 6.5 + h * 15.5;
        let len = 7 + (h * (rows as f32 * 0.58).max(8.0)) as usize;
        let head = ((t * speed + h * rows as f32 * 5.0) as usize) % (rows + len + 4);
        let col_base = if is_neon {
            let hue = ((x as f32 * 0.08 + t * 0.25).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            Rgb::new(0, 235, 255).lerp(Rgb::new(255, 65, 210), hue)
        } else {
            Rgb::new(34, 232, 92)
        };
        let head_tint = if is_neon {
            Rgb::new(240, 255, 255)
        } else {
            Rgb::new(220, 255, 235)
        };

        for k in 0..len {
            if head >= k {
                let y = head - k;
                if y < rows {
                    let fade = 1.0 - k as f32 / len as f32;
                    let flicker_slot = hash2(x as i32, y as i32 + (t * 10.0) as i32, seed + 3);
                    let flicker = if k == 0 || flicker_slot > 0.85 {
                        (t * 21.0 + x as f32) as usize
                    } else {
                        0
                    };
                    let idx = (x * 7 + y * 13 + (h * 30.0) as usize + flicker) % glyphs.len();
                    let mut c = if k == 0 {
                        head_tint
                    } else if k == 1 {
                        col_base.lerp(head_tint, 0.58)
                    } else if k == 2 {
                        col_base.lerp(head_tint, 0.28)
                    } else {
                        col_base.shade(0.14 + 0.86 * fade.powf(1.65))
                    };
                    if mouse.inside {
                        let d2 = (x as f32 - mx).powi(2) + (y as f32 - my).powi(2) * 2.2;
                        if d2 < 64.0 {
                            c = c.lerp(Rgb::WHITE, (1.0 - d2 / 64.0) * 0.72);
                        }
                    }
                    grid.set(x, y, glyphs[idx], c);
                }
            }
        }
    }
}

fn render_starfield(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(2, 4, 11));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5
        + if mouse.inside {
            (mouse.x - 0.5) * 10.0
        } else {
            0.0
        };
    let cy = rows as f32 * 0.5
        + if mouse.inside {
            (mouse.y - 0.5) * 6.0
        } else {
            0.0
        };
    let tints = [
        Rgb::new(155, 200, 255),
        Rgb::new(240, 245, 255),
        Rgb::new(255, 225, 175),
        Rgb::new(150, 245, 255),
    ];
    for i in 0..220 {
        let a = hash2(i, 1, seed) * TAU;
        let speed = 0.22 + hash2(i, 2, seed) * 0.95;
        let z = ((hash2(i, 3, seed) + t * speed * 0.28) % 1.0).max(0.04);
        let r = (1.0 - z).powf(1.35) * 0.9;
        let x = (cx + a.cos() * r * cols as f32 * 0.65).round() as isize;
        let y = (cy + a.sin() * r * rows as f32 * 0.65).round() as isize;
        let bright = (1.0 - z).clamp(0.12, 1.0);
        let ch = if bright > 0.85 {
            b'*'
        } else if bright > 0.6 {
            b'+'
        } else if bright > 0.35 {
            b'.'
        } else {
            b'\''
        };
        let col = tints[(i as usize) % tints.len()].lerp(Rgb::WHITE, bright * 0.65);
        grid.set_i(x, y, ch, col.shade(bright));
        if bright > 0.78 {
            let tx = (cx + a.cos() * (r - 0.04).max(0.0) * cols as f32 * 0.65).round() as isize;
            let ty = (cy + a.sin() * (r - 0.04).max(0.0) * rows as f32 * 0.65).round() as isize;
            grid.set_i(tx, ty, b'.', col.shade(bright * 0.55));
        }
    }
}

fn render_galaxy(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let neon = id.contains("neon");
    grid.clear(Rgb::new(3, 2, 10));
    let cols = grid.cols;
    let rows = grid.rows;
    draw_stars_and_meteors(grid, rows, t * 0.4, seed.wrapping_add(19), 0.012, false);

    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let ramp = b" .,:;+*#%@";
    let pal = if neon {
        [
            Rgb::new(40, 15, 110),
            Rgb::new(255, 65, 210),
            Rgb::new(70, 245, 255),
            Rgb::WHITE,
        ]
    } else {
        [
            Rgb::new(30, 42, 120),
            Rgb::new(115, 105, 245),
            Rgb::new(255, 195, 130),
            Rgb::WHITE,
        ]
    };
    let nebula_pink = if neon {
        Rgb::new(255, 75, 230)
    } else {
        Rgb::new(245, 105, 165)
    };
    let nebula_cyan = Rgb::new(85, 225, 255);

    for y in 0..rows {
        for x in 0..cols {
            let ux = (x as f32 - cx) / (cols as f32 * 0.44).max(1.0);
            let uy = (y as f32 - cy) / (rows as f32 * 0.44).max(1.0) * 1.15;
            // Subtle tilt rotation for dramatic galactic disk perspective
            let tx = ux * 0.92 - uy * 0.38;
            let ty = (ux * 0.38 + uy * 0.92) * 1.45;
            let r = (tx * tx + ty * ty).sqrt();
            if r > 1.32 {
                continue;
            }
            let angle = ty.atan2(tx);
            let log_r = (r + 0.14).ln();
            let spiral = angle - log_r * 3.1 + t * 0.36;
            let main_arms = (spiral * 2.0).cos().powi(2);
            let sub_arms = ((spiral + 0.65) * 4.0).cos().powi(2) * 0.35;
            let dust_lane = ((spiral - 0.5) * 2.0).cos().max(0.0).powi(3);
            let clump = fbm2(tx * 4.5 + t * 0.08, ty * 4.5, 2, seed.wrapping_add(31));
            let core = (-r * r * 6.5).exp() * 1.15;
            let halo = (-r * r * 1.8).exp() * 0.25;

            let arm_density = ((main_arms + sub_arms) * (1.0 - r * 0.68).max(0.0)
                - dust_lane * 0.22 * (1.0 - core).max(0.0))
            .max(0.0);
            let v = (arm_density * (0.65 + clump * 0.6) + core + halo).clamp(0.0, 1.0);
            if v > 0.19 {
                let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                let mut col = gradient(&pal, v);
                if r > 0.22 && r < 0.95 && main_arms > 0.72 && clump > 0.62 {
                    col = col.lerp(nebula_pink, 0.45);
                } else if r > 0.45 && main_arms > 0.6 && clump < 0.36 {
                    col = col.lerp(nebula_cyan, 0.35);
                }
                grid.set(x, y, ramp[idx], col);
            }
        }
    }
}

fn render_black_hole(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let eclipse = id == "sonnenfinsternis";
    grid.clear(Rgb::new(2, 2, 6));
    let cols = grid.cols;
    let rows = grid.rows;
    draw_stars_and_meteors(grid, rows, t * 0.3, seed, 0.011, false);

    let cx = cols as f32 * 0.5
        + if mouse.inside {
            (mouse.x - 0.5) * 6.0
        } else {
            0.0
        };
    let cy = rows as f32 * 0.5
        + if mouse.inside {
            (mouse.y - 0.5) * 4.0
        } else {
            0.0
        };
    let ramp = b" .:-=+*#%@";
    let pal = [
        Rgb::new(95, 18, 8),
        Rgb::new(255, 105, 22),
        Rgb::new(255, 215, 115),
        Rgb::WHITE,
    ];

    for y in 0..rows {
        for x in 0..cols {
            let dx = (x as f32 - cx) / (rows as f32 * 0.52).max(1.0) * 0.95;
            let dy = (y as f32 - cy) / (rows as f32 * 0.35).max(1.0);
            let r = (dx * dx + dy * dy).sqrt();
            if r < 0.44 {
                grid.set(x, y, b' ', Rgb::BLACK);
                continue; // Event horizon shadow / lunar disk
            }
            let photon_ring = (-(r - 0.48).abs() * 14.0).exp();

            if eclipse {
                let ang = dy.atan2(dx);
                let streamers = (0.55 + 0.45 * (ang * 7.0 + t * 0.6).sin())
                    * (0.7 + 0.3 * (ang * 13.0 - t * 0.9).cos());
                let corona = (-(r - 0.46).max(0.0) * 2.4).exp() * streamers;
                let diamond = (-((dx + 0.34).powi(2) + (dy + 0.28).powi(2)) * 28.0).exp();
                let v = (photon_ring + corona * 0.85 + diamond * 1.2).clamp(0.0, 1.0);
                if v > 0.12 {
                    let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                    let col = if diamond > 0.25 {
                        Rgb::new(205, 235, 255).lerp(Rgb::WHITE, diamond.clamp(0.0, 1.0))
                    } else {
                        gradient(&pal, v)
                    };
                    grid.set(x, y, ramp[idx], col);
                }
            } else {
                // Swirling flat accretion disk
                let dr = (dx * dx + (dy * 3.3).powi(2)).sqrt();
                let doppler = (0.65 - dx * 0.38).clamp(0.32, 1.32);
                let disk = if dr > 0.42 && dr < 2.35 {
                    let ang = (dy * 3.3).atan2(dx) + t * (2.2 / dr.max(0.45));
                    let streak = 0.55 + 0.45 * (ang * 3.0 + dr * 3.5).sin();
                    let radial = (1.0 - (dr - 0.42) / 1.93).powf(1.25);
                    streak * radial * doppler
                } else {
                    0.0
                };
                // Upper and lower gravitationally lensed photon arcs
                let lensed_y = dy.abs();
                let lr = (dx * dx * 0.9 + (lensed_y * 1.08).powi(2)).sqrt();
                let lens_arc = if lensed_y > 0.18 && lr > 0.45 && lr < 0.98 {
                    let arc_band = (-(lr - 0.58).abs() * 7.5).exp();
                    let ang = dy.atan2(dx) + t * 1.5;
                    arc_band * (0.65 + 0.35 * (ang * 4.0).sin()) * doppler
                } else {
                    0.0
                };
                let v = (photon_ring * 1.15 + disk * 0.88 + lens_arc * 0.78).clamp(0.0, 1.0);
                if v > 0.13 {
                    let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                    let mut col = gradient(&pal, v);
                    if dx < -0.25 && v > 0.55 {
                        col = col.lerp(Rgb::new(235, 248, 255), 0.35);
                    }
                    grid.set(x, y, ramp[idx], col);
                }
            }
        }
    }
}

fn render_ring_planet(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let blue = id == "blauer-planet";
    grid.clear(Rgb::new(3, 5, 13));
    let cols = grid.cols;
    let rows = grid.rows;
    draw_stars_and_meteors(grid, rows, t * 0.4, seed, 0.014, false);

    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let pr = (rows as f32 * 0.33).max(4.5);
    let ramp = b" .:-=+*#%@";
    let tilt = 0.24f32;
    let (sin_tilt, cos_tilt) = tilt.sin_cos();

    for y in 0..rows {
        for x in 0..cols {
            let dx = (x as f32 - cx) * 0.52;
            let dy = y as f32 - cy;
            let r = (dx * dx + dy * dy).sqrt();

            // Tilted ring coordinates
            let rx = dx * cos_tilt - dy * sin_tilt;
            let ry_unflat = dx * sin_tilt + dy * cos_tilt;
            let ry = ry_unflat * 3.15;
            let rr = (rx * rx + ry * ry).sqrt();
            let in_ring = !blue && rr > pr * 1.24 && rr < pr * 2.28;
            let cassini_gap = rr > pr * 1.78 && rr < pr * 1.88;
            let ring_front = ry_unflat > 0.0;

            if in_ring && !cassini_gap && (!ring_front && r > pr || ring_front) {
                let norm_r = (rr - pr * 1.24) / (pr * 1.04);
                let bands = 0.55 + 0.45 * (norm_r * 22.0 + t * 0.2).sin();
                let ring_bright = if norm_r < 0.52 {
                    bands * 0.98
                } else {
                    bands * 0.72
                };
                // Subtle planet shadow cast across the rear-right side of rings
                let shadow = if !ring_front && dx > pr * 0.15 && dy < pr * 0.4 {
                    0.35
                } else {
                    1.0
                };
                let ch = if ring_bright > 0.78 {
                    b'='
                } else if ring_bright > 0.48 {
                    b'-'
                } else {
                    b':'
                };
                let col = Rgb::new(195, 165, 130)
                    .lerp(Rgb::new(248, 228, 195), ring_bright)
                    .shade(ring_bright * shadow);
                grid.set(x, y, ch, col);
                if ring_front {
                    continue;
                }
            }

            if r <= pr {
                let nx = dx / pr;
                let ny = dy / pr;
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let light = (nx * -0.52 - ny * 0.28 + nz * 0.8).clamp(0.06, 1.0);
                let rim = ((1.0 - nz).powf(2.6) * 0.45).clamp(0.0, 0.45);
                let band = fbm2(nx * 2.4 + t * 0.12, ny * 3.8, 3, seed);
                let col = if blue {
                    let surf = if band > 0.62 {
                        Rgb::new(225, 240, 250) // cloud / polar cap
                    } else if band > 0.52 {
                        Rgb::new(62, 185, 110) // land
                    } else {
                        Rgb::new(30, 108, 225) // ocean
                    };
                    surf.shade(light * 1.15)
                        .lerp(Rgb::new(90, 195, 255), rim * light)
                } else {
                    let pal = [
                        Rgb::new(135, 82, 52),
                        Rgb::new(212, 158, 105),
                        Rgb::new(248, 222, 175),
                        Rgb::new(188, 148, 112),
                    ];
                    gradient(&pal, (band + ny * 0.18).clamp(0.0, 1.0))
                        .shade(light * 1.12)
                        .lerp(Rgb::new(255, 228, 185), rim * light * 0.6)
                };
                let idx = ((light * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], col);
            } else if r < pr * 1.16 {
                let glow = (1.0 - (r - pr) / (pr * 0.16)).clamp(0.0, 1.0);
                let atm_col = if blue {
                    Rgb::new(85, 190, 255)
                } else {
                    Rgb::new(245, 210, 155)
                };
                if glow > 0.3 {
                    grid.blend_set(x, y, b'.', atm_col, glow * 0.4);
                }
            }
        }
    }
}

fn render_hyperspace(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(2, 4, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5
        + if mouse.inside {
            (mouse.x - 0.5) * 10.0
        } else {
            0.0
        };
    let cy = rows as f32 * 0.5
        + if mouse.inside {
            (mouse.y - 0.5) * 6.0
        } else {
            0.0
        };
    for i in 0..160 {
        let a = hash2(i, 5, seed) * TAU;
        let p = ((hash2(i, 9, seed) + t * 0.92) % 1.0).max(0.05);
        let r0 = p * p * 0.95;
        let r1 = (p + 0.16).powi(2) * 0.95;
        let x0 = (cx + a.cos() * r0 * cols as f32 * 0.65) as isize;
        let y0 = (cy + a.sin() * r0 * rows as f32 * 0.65) as isize;
        let x1 = (cx + a.cos() * r1 * cols as f32 * 0.65) as isize;
        let y1 = (cy + a.sin() * r1 * rows as f32 * 0.65) as isize;
        let col = Rgb::new(85, 175, 255).lerp(Rgb::WHITE, p);
        let ch = if p > 0.68 {
            b'*'
        } else if a.cos().abs() > a.sin().abs() {
            b'-'
        } else {
            b'|'
        };
        grid.draw_line(x0, y0, x1, y1, ch, col);
    }
}

fn render_constellations(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(3, 6, 16));
    let cols = grid.cols;
    let rows = grid.rows;
    draw_stars_and_meteors(grid, rows, t * 0.6, seed.wrapping_add(41), 0.015, true);

    let mut stars = [(0isize, 0isize); 18];
    for (i, slot) in stars.iter_mut().enumerate() {
        let sx = (hash2(i as i32, 3, seed) * (cols.saturating_sub(8) as f32) + 4.0) as isize;
        let sy = (hash2(i as i32, 7, seed) * (rows.saturating_sub(6) as f32) + 3.0) as isize;
        *slot = (sx, sy);
    }
    for i in 0..stars.len() {
        for j in (i + 1)..stars.len() {
            let dx = stars[i].0 - stars[j].0;
            let dy = stars[i].1 - stars[j].1;
            let d2 = dx * dx + dy * dy * 3;
            if d2 < 290 && (i + j) % 2 == 0 {
                grid.draw_line(
                    stars[i].0,
                    stars[i].1,
                    stars[j].0,
                    stars[j].1,
                    b'.',
                    Rgb::new(65, 118, 195),
                );
            }
        }
    }
    for (idx, &(sx, sy)) in stars.iter().enumerate() {
        let tw = 0.65 + 0.35 * (t * 2.2 + idx as f32).sin();
        let ch = if tw > 0.85 { b'*' } else { b'+' };
        grid.set_i(sx, sy, ch, Rgb::new(220, 238, 255).shade(tw));
    }
    if mouse.inside {
        grid.set_i(
            (mouse.x * cols as f32) as isize,
            (mouse.y * rows as f32) as isize,
            b'*',
            Rgb::WHITE,
        );
    }
}

// ---------------------------------------------------------------------------
// Water & Ocean Families
// ---------------------------------------------------------------------------

fn render_ocean(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let neon = id == "neonwal";
    grid.clear(if neon {
        Rgb::new(4, 7, 22)
    } else {
        Rgb::new(5, 13, 30)
    });
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = (rows * 2 / 5).max(4);

    draw_stars_and_meteors(grid, horizon, t, seed, 0.016, !neon);

    // Moon with soft halo
    let mx = cols as f32 * 0.72;
    let my = horizon as f32 * 0.42;
    let moon_col = if neon {
        Rgb::new(155, 240, 255)
    } else {
        Rgb::new(248, 238, 198)
    };
    draw_moon(
        grid,
        mx,
        my,
        (horizon as f32 * 0.24).max(1.8),
        false,
        moon_col,
    );

    // Layered rolling swells with foamy crests and shimmering moonpath
    for y in horizon..rows {
        let depth = (y - horizon) as f32 / (rows - horizon).max(1) as f32;
        let moon_dx_scale = 2.5 + depth * 12.0;
        for x in 0..cols {
            let fx = x as f32;
            let wave1 =
                (fx * (0.14 - depth * 0.04) + t * (1.5 + depth * 1.4) + y as f32 * 0.65).sin();
            let wave2 = (fx * 0.07 - t * 0.95 + y as f32 * 1.25).cos() * 0.55;
            let wave = wave1 + wave2;
            let moon_dx = (fx - mx).abs();
            let moonpath = (-(moon_dx / moon_dx_scale).powi(2)).exp()
                * (0.5 + 0.5 * (y as f32 * 0.9 + t * 2.8 + fx * 0.12).sin());

            let deep = if neon {
                Rgb::new(10, 26, 78)
            } else {
                Rgb::new(10, 44, 96)
            };
            let crest = if neon {
                Rgb::new(70, 240, 255)
            } else {
                Rgb::new(105, 195, 240)
            };
            let foam = wave > 1.05;
            let ch = if y == horizon {
                b'~'
            } else if moonpath > 0.52 {
                if moonpath > 0.78 {
                    b'~'
                } else {
                    b'='
                }
            } else if foam {
                b'~'
            } else if wave > 0.35 {
                b'^'
            } else if wave > -0.25 {
                b'-'
            } else if wave > -0.75 {
                b'='
            } else {
                b'.'
            };
            let mut col = deep.lerp(crest, (wave * 0.36 + 0.36 + depth * 0.18).clamp(0.0, 1.0));
            if foam {
                col = col.lerp(Rgb::new(225, 245, 255), 0.7);
            }
            if moonpath > 0.3 {
                col = col.lerp(moon_col, (moonpath * 0.85).clamp(0.0, 0.9));
            }
            grid.set(x, y, ch, col.shade(0.68 + depth * 0.32));
        }
    }

    if id == "piratenschiff" && cols > 24 && rows > 12 {
        let sx = ((cols as f32 * 0.45) + (t * 0.7).sin() * 8.0) as isize;
        let sy = horizon as isize + 1 + (t * 1.9).sin().round() as isize;
        let ship = [
            "       |\\        ",
            "       | \\   |\\  ",
            "   |\\  |__\\  | \\ ",
            "   |_\\ |     |__\\",
            " __|___|_____|___",
            " \\~~~~~~~~~~~~~~/",
            "  \\____________/ ",
        ];
        for (ry, line) in ship.iter().enumerate() {
            for (rx, ch) in line.bytes().enumerate() {
                if ch != b' ' {
                    let c = if ry < 4 {
                        Rgb::new(225, 215, 195)
                    } else if ch == b'~' {
                        Rgb::new(255, 215, 120)
                    } else {
                        Rgb::new(155, 110, 75)
                    };
                    grid.set_i(sx - 8 + rx as isize, sy - 5 + ry as isize, ch, c);
                }
            }
        }
    }
}

fn render_waterfall(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(4, 14, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    let left = cols * 3 / 10;
    let right = cols * 7 / 10;
    let pool_y = rows * 3 / 4;

    // Canyon cliffs with moss and depth shading
    for y in 0..pool_y {
        let ledge_l = left.saturating_sub(((y as f32 * 0.08).sin().abs() * 2.0) as usize);
        let ledge_r = right.saturating_add(((y as f32 * 0.09).cos().abs() * 2.0) as usize);
        for x in 0..cols {
            if x >= ledge_l && x <= ledge_r {
                let flow = hash2(x as i32, (y as f32 - t * 18.0) as i32, seed);
                let edge_dist = (x - ledge_l).min(ledge_r - x);
                let froth = edge_dist < 2 || y < 2 || y + 3 >= pool_y;
                let ch = if froth && flow > 0.3 {
                    b'*'
                } else if flow > 0.78 {
                    b'|'
                } else if flow > 0.5 {
                    b'!'
                } else if flow > 0.28 {
                    b':'
                } else {
                    b'.'
                };
                let col = if froth {
                    Rgb::new(175, 232, 255).lerp(Rgb::WHITE, (flow * 0.85).clamp(0.0, 1.0))
                } else {
                    Rgb::new(38, 138, 215)
                        .lerp(Rgb::new(205, 245, 255), (flow * 0.72).clamp(0.0, 1.0))
                };
                grid.set(x, y, ch, col);
            } else {
                let rock = fbm2(x as f32 * 0.14, y as f32 * 0.18, 2, seed.wrapping_add(7));
                if y == 0 || (x == ledge_l.saturating_sub(1) || x == ledge_r + 1) {
                    grid.set(x, y, b'#', Rgb::new(42, 118, 72));
                } else if rock > 0.38 {
                    let ch = if rock > 0.72 {
                        b'#'
                    } else if rock > 0.55 {
                        b'%'
                    } else {
                        b':'
                    };
                    let shade = 0.55
                        + (1.0 - (x.abs_diff(cols / 2) as f32 / (cols as f32 * 0.5).max(1.0)))
                            * 0.35;
                    grid.set(x, y, ch, Rgb::new(56, 72, 74).shade(shade.clamp(0.3, 1.0)));
                }
            }
        }
    }

    // Churning misty pool with ripples
    for y in pool_y..rows {
        let depth = (y - pool_y) as f32 / (rows - pool_y).max(1) as f32;
        for x in 0..cols {
            let fx = x as f32;
            let in_splash = x + 3 >= left && x <= right + 3 && y < pool_y + 3;
            let wave = (fx * 0.22 + t * 2.4 + y as f32 * 0.9).sin();
            if in_splash && hash2(x as i32, y as i32 + (t * 8.0) as i32, seed) > 0.3 {
                grid.set(
                    x,
                    y,
                    if wave > 0.2 { b'~' } else { b'*' },
                    Rgb::new(195, 240, 255),
                );
            } else {
                let ch = if wave > 0.55 {
                    b'~'
                } else if wave > -0.2 {
                    b'-'
                } else {
                    b'.'
                };
                grid.set(
                    x,
                    y,
                    ch,
                    Rgb::new(22, 92, 148)
                        .lerp(Rgb::new(125, 215, 245), (wave * 0.4 + 0.4).clamp(0.0, 1.0))
                        .shade(0.95 - depth * 0.3),
                );
            }
        }
    }

    // Rising mist spray particles
    for i in 0..28 {
        let p = (hash2(i, 3, seed) + t * 0.55).fract();
        let mx = left as isize + ((hash2(i, 7, seed) * (right - left + 6) as f32) as isize) - 3;
        let my = pool_y as isize - (p * 5.0) as isize;
        let ch = if p < 0.4 { b'*' } else { b'.' };
        grid.blend_set_i(mx, my, ch, Rgb::new(215, 242, 255), (1.0 - p) * 0.75);
    }

    // Cliff-top pine trees
    draw_pine_tree(
        grid,
        left.saturating_sub(5) as isize,
        5,
        5,
        Rgb::new(38, 128, 78),
    );
    draw_pine_tree(
        grid,
        right.saturating_add(5) as isize,
        5,
        5,
        Rgb::new(38, 128, 78),
    );
}

fn render_aquarium(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let reef = id == "korallenriff";
    grid.clear(if reef {
        Rgb::new(4, 18, 32)
    } else {
        Rgb::new(3, 13, 26)
    });
    let cols = grid.cols;
    let rows = grid.rows;

    // Sunlit underwater caustic shafts from above
    for y in 0..rows.saturating_sub(2) {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let ray =
                ((fx * 9.0 - fy * 3.5 + t * 0.45).sin() * 0.5 + 0.5).powf(5.0) * (1.0 - fy * 0.78);
            if ray > 0.24 {
                grid.blend_set(x, y, b'.', Rgb::new(90, 205, 245), ray * 0.55);
            }
        }
    }

    // Sandy seafloor
    for x in 0..cols {
        let bump = ((x as f32 * 0.14).sin() * 0.7).round() as isize;
        let fy = (rows as isize - 1 + bump).clamp(0, rows.saturating_sub(1) as isize) as usize;
        grid.set(x, fy, b'~', Rgb::new(155, 135, 95));
        if fy + 1 < rows {
            grid.set(x, fy + 1, b'.', Rgb::new(115, 95, 65));
        }
    }

    // Rising bubble streams
    for i in 0..28 {
        let bx = (hash2(i, 2, seed) * cols as f32) as usize;
        let sway = ((t * 2.2 + i as f32).sin() * 0.8).round() as isize;
        let by = rows.saturating_sub(2).saturating_sub(
            ((t * (3.0 + hash2(i, 4, seed) * 4.5) + i as f32 * 3.0) as usize) % rows.max(1),
        );
        grid.set_i(
            bx as isize + sway,
            by as isize,
            if i % 4 == 0 {
                b'O'
            } else if i % 2 == 0 {
                b'o'
            } else {
                b'.'
            },
            Rgb::new(165, 232, 255),
        );
    }

    // Swaying kelp & coral formations
    for x in (3..cols).step_by(6) {
        let h = 3 + (hash2(x as i32, 9, seed) * 7.0) as usize;
        let is_coral = reef && x % 12 == 3;
        for k in 0..h {
            let sway = ((t * 2.0 + x as f32 * 0.3 + k as f32 * 0.55).sin()).round() as isize;
            let col = if is_coral {
                if k % 2 == 0 {
                    Rgb::new(255, 105, 145)
                } else {
                    Rgb::new(255, 165, 110)
                }
            } else {
                Rgb::new(38, 165, 98).lerp(Rgb::new(95, 225, 145), k as f32 / h.max(1) as f32)
            };
            let ch = if is_coral {
                if k + 1 == h {
                    b'Y'
                } else {
                    b'|'
                }
            } else if (k as isize + sway) % 2 == 0 {
                b'('
            } else {
                b')'
            };
            grid.set_i(
                x as isize + sway,
                (rows.saturating_sub(2 + k)) as isize,
                ch,
                col,
            );
        }
    }

    // Detailed multi-char swimming fish with waving tails
    let fish_colors = [
        Rgb::new(255, 165, 55),
        Rgb::new(255, 95, 130),
        Rgb::new(95, 225, 255),
        Rgb::new(255, 230, 85),
        Rgb::new(165, 135, 255),
    ];
    for i in 0..10 {
        let speed = 4.2 + hash2(i, 8, seed) * 6.5;
        let dir_right = i % 2 == 0;
        let raw_x = ((t * speed + i as f32 * 13.0) as usize) % (cols + 14);
        let fx = if dir_right {
            raw_x as isize - 7
        } else {
            cols as isize + 6 - raw_x as isize
        };
        let bob = (t * 2.1 + i as f32 * 1.4).sin().round() as isize;
        let mut fy = ((0.16 + hash2(i, 12, seed) * 0.62) * rows as f32) as isize + bob;
        if mouse.inside {
            let target_y = (mouse.y * rows as f32) as isize;
            fy += ((target_y - fy) / 6).clamp(-2, 2);
        }
        let tail_up = (t * 7.0 + i as f32).sin() > 0.0;
        let sprite = if i % 3 == 0 {
            if dir_right {
                if tail_up {
                    ">((o>"
                } else {
                    "<((o>"
                }
            } else if tail_up {
                "<o))<"
            } else {
                "<o))>"
            }
        } else if dir_right {
            if tail_up {
                "><>"
            } else {
                "=<>"
            }
        } else if tail_up {
            "<><"
        } else {
            "<>="
        };
        let c = fish_colors[i as usize % fish_colors.len()];
        for (k, ch) in sprite.bytes().enumerate() {
            grid.set_i(fx + k as isize, fy, ch, c);
        }
    }
}

fn render_koi(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let neon = id == "neonkoi";
    grid.clear(if neon {
        Rgb::new(3, 6, 16)
    } else {
        Rgb::new(5, 22, 28)
    });
    let cols = grid.cols;
    let rows = grid.rows;

    // Lily pads floating gently
    for i in 0..4 {
        let lx = (0.14 + hash2(i, 9, seed) * 0.72) * cols as f32;
        let ly = (0.18 + hash2(i, 14, seed) * 0.64) * rows as f32;
        let pad_col = if neon {
            Rgb::new(28, 125, 115)
        } else {
            Rgb::new(42, 138, 72)
        };
        grid.put_str(
            (lx - 2.0).max(0.0) as usize,
            ly.max(0.0) as usize,
            " (o) ",
            pad_col,
        );
        grid.put_str(
            (lx - 1.0).max(0.0) as usize,
            (ly - 1.0).max(0.0) as usize,
            "___",
            pad_col.shade(0.8),
        );
    }

    // Water ripples (mouse or ambient)
    let rx = if mouse.inside {
        mouse.x * cols as f32
    } else {
        cols as f32 * (0.5 + (t * 0.25).sin() * 0.2)
    };
    let ry = if mouse.inside {
        mouse.y * rows as f32
    } else {
        rows as f32 * 0.5
    };
    for y in 0..rows {
        for x in 0..cols {
            let d = ((x as f32 - rx).powi(2) + (y as f32 - ry).powi(2) * 3.0).sqrt();
            let ring = ((d - t * 8.5) * 0.85).sin();
            if d < 20.0 && ring > 0.78 {
                let fade = 1.0 - d / 20.0;
                grid.blend_set(x, y, b'~', Rgb::new(130, 225, 240), fade * 0.75);
            }
        }
    }

    // Detailed undulating koi with tapering tail fins and calico spots
    for i in 0..6 {
        let phase = t * (0.42 + i as f32 * 0.08) + hash2(i, 1, seed) * TAU;
        let col = if neon {
            if i % 2 == 0 {
                Rgb::new(255, 85, 195)
            } else {
                Rgb::new(65, 240, 255)
            }
        } else if i % 3 == 0 {
            Rgb::new(255, 118, 42)
        } else if i % 3 == 1 {
            Rgb::new(250, 242, 225)
        } else {
            Rgb::new(255, 198, 72)
        };
        let spot_col = Rgb::new(255, 78, 35);
        for seg in (0..9).rev() {
            let sp = phase - seg as f32 * 0.11;
            let sx = (cols as f32 * 0.5 + sp.cos() * cols as f32 * 0.36) as isize;
            let sy = (rows as f32 * 0.5 + (sp * 1.35).sin() * rows as f32 * 0.31) as isize;
            let ch = if seg == 0 {
                b'@'
            } else if seg < 3 {
                b'O'
            } else if seg < 6 {
                b'o'
            } else if seg < 8 {
                b'-'
            } else {
                b'~'
            };
            let sc = if !neon && i % 3 == 1 && (seg == 2 || seg == 4) {
                spot_col
            } else {
                col.shade(1.0 - seg as f32 * 0.075)
            };
            grid.set_i(sx, sy, ch, sc);
            if seg == 2 || seg == 3 {
                grid.set_i(sx, sy + 1, b'.', col.shade(0.65));
            }
        }
    }
}

fn render_jellyfish(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let neon = id == "neonqualle";
    grid.clear(Rgb::new(3, 4, 16));
    let cols = grid.cols;
    let rows = grid.rows;

    // Drifting bioluminescent plankton specks
    for i in 0..36 {
        let px = ((hash2(i, 2, seed) * cols as f32 + (t * 0.4 + i as f32).sin() * 2.0)
            .rem_euclid(cols.max(1) as f32)) as usize;
        let py =
            ((hash2(i, 5, seed) * rows as f32 - t * 0.8).rem_euclid(rows.max(1) as f32)) as usize;
        let tw = 0.4 + 0.6 * (t * 2.5 + i as f32).sin().abs();
        grid.set(px, py, b'.', Rgb::new(110, 215, 255).shade(tw * 0.7));
    }

    for i in 0..5 {
        let pulse = (t * 2.6 + i as f32 * 1.3).sin();
        let jx =
            (hash2(i, 3, seed) * 0.76 + 0.12) * cols as f32 + (t * 0.65 + i as f32).sin() * 4.5;
        let jy = ((hash2(i, 7, seed) - t * 0.075).rem_euclid(1.0)) * rows as f32;
        let col = if neon {
            if i % 2 == 0 {
                Rgb::new(255, 85, 235)
            } else {
                Rgb::new(75, 240, 255)
            }
        } else if i % 2 == 0 {
            Rgb::new(155, 175, 255)
        } else {
            Rgb::new(210, 145, 255)
        };
        let bell_top = if pulse > 0.2 { " .---. " } else { " .===. " };
        let bell_mid = if pulse > 0.2 { "(#####)" } else { "(=====)" };
        let ix = jx.round() as isize;
        let iy = jy.round() as isize;
        grid.put_str(
            ix.saturating_sub(3) as usize,
            iy.saturating_sub(1) as usize,
            bell_top,
            col.lerp(Rgb::WHITE, 0.35),
        );
        grid.put_str(ix.saturating_sub(3) as usize, iy as usize, bell_mid, col);

        // Trailing undulating tentacles
        for k in 1..8 {
            let sway1 = ((t * 3.1 + k as f32 * 0.65 + i as f32).sin() * 1.2).round() as isize;
            let sway2 = ((t * 2.7 + k as f32 * 0.8 + i as f32 + 1.2).sin() * 1.2).round() as isize;
            let fade = (0.85 - k as f32 * 0.09).clamp(0.18, 0.9);
            grid.set_i(ix - 2 + sway1, iy + k, b'~', col.shade(fade));
            grid.set_i(ix + sway2, iy + k, b':', col.shade(fade * 0.95));
            grid.set_i(ix + 2 + sway1, iy + k, b'~', col.shade(fade * 0.85));
        }
    }
}

fn render_underwater(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(3, 18, 38));
    let cols = grid.cols;
    let rows = grid.rows;
    for y in 0..rows {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let ray =
                ((fx * 8.0 - fy * 3.0 + t * 0.5).sin() * 0.5 + 0.5).powf(4.0) * (1.0 - fy * 0.7);
            if ray > 0.22 {
                let ch = if ray > 0.65 { b'/' } else { b'.' };
                grid.set(x, y, ch, Rgb::new(75, 195, 245).shade(ray));
            } else if hash2(x as i32, y as i32, seed) > 0.992 {
                grid.set(x, y, b'o', Rgb::new(155, 230, 255).shade(0.65));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Landscapes, Sky, Nature, Fire Families
// ---------------------------------------------------------------------------

fn render_landscape(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let is_ice = id == "eisberge";
    let is_autumn = id == "herbstwald";
    let is_lake = id == "bergsee";
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = if is_lake || is_ice {
        (rows * 3 / 5).max(8)
    } else {
        rows
    };

    let sky = if is_autumn {
        Rgb::new(32, 16, 10)
    } else if is_ice {
        Rgb::new(7, 18, 36)
    } else {
        Rgb::new(6, 11, 24)
    };
    grid.clear(sky);

    if is_autumn {
        // Warm sunset horizon glow
        for y in 0..rows {
            let fy = y as f32 / rows.max(1) as f32;
            if fy > 0.2 && fy < 0.6 {
                let g = ((fy - 0.2) / 0.4).sin() * 0.35;
                for x in 0..cols {
                    if x % 3 == 0 {
                        grid.blend_set(x, y, b'.', Rgb::new(235, 125, 55), g);
                    }
                }
            }
        }
    } else {
        draw_stars_and_meteors(grid, horizon.saturating_sub(2), t, seed, 0.015, is_lake);
        let moon_col = if is_ice {
            Rgb::new(205, 238, 255)
        } else {
            Rgb::new(248, 242, 215)
        };
        draw_moon(
            grid,
            cols as f32 * 0.78,
            horizon as f32 * 0.26,
            (rows as f32 * 0.08).max(2.0),
            is_lake,
            moon_col,
        );
    }

    // Soft drifting clouds
    for y in 2..(horizon / 2).max(3) {
        for x in 0..cols {
            let c = fbm2(
                x as f32 * 0.065 + t * 0.09,
                y as f32 * 0.26,
                2,
                seed.wrapping_add(77),
            );
            if c > 0.64 {
                let col = if is_autumn {
                    Rgb::new(215, 130, 80)
                } else {
                    Rgb::new(115, 145, 195)
                };
                grid.blend_set(
                    x,
                    y,
                    if c > 0.72 { b'~' } else { b'.' },
                    col,
                    (c - 0.62) * 1.4,
                );
            }
        }
    }

    // 3 parallax mountain / iceberg layers with snow caps & atmospheric depth shading
    let layers: [(f32, f32, f32, Rgb, Rgb); 3] = if is_ice {
        [
            (
                0.66,
                0.26,
                0.055,
                Rgb::new(62, 118, 175),
                Rgb::new(185, 230, 255),
            ),
            (
                0.79,
                0.31,
                0.085,
                Rgb::new(82, 152, 212),
                Rgb::new(220, 246, 255),
            ),
            (0.95, 0.22, 0.13, Rgb::new(118, 196, 242), Rgb::WHITE),
        ]
    } else if is_autumn {
        [
            (
                0.45,
                0.24,
                0.05,
                Rgb::new(88, 42, 32),
                Rgb::new(165, 82, 42),
            ),
            (
                0.62,
                0.22,
                0.075,
                Rgb::new(142, 62, 28),
                Rgb::new(235, 128, 45),
            ),
            (
                0.78,
                0.18,
                0.11,
                Rgb::new(185, 85, 32),
                Rgb::new(255, 185, 65),
            ),
        ]
    } else if id == "bambus" || id == "dschungel" {
        [
            (
                0.46,
                0.28,
                0.05,
                Rgb::new(24, 72, 54),
                Rgb::new(48, 128, 78),
            ),
            (
                0.64,
                0.24,
                0.08,
                Rgb::new(32, 108, 62),
                Rgb::new(72, 178, 95),
            ),
            (
                0.82,
                0.16,
                0.12,
                Rgb::new(48, 145, 76),
                Rgb::new(115, 215, 120),
            ),
        ]
    } else {
        [
            (
                0.68,
                0.38,
                0.05,
                Rgb::new(42, 66, 105),
                Rgb::new(165, 195, 232),
            ),
            (
                0.82,
                0.34,
                0.082,
                Rgb::new(56, 86, 128),
                Rgb::new(210, 230, 250),
            ),
            (
                0.97,
                0.21,
                0.12,
                Rgb::new(36, 72, 86),
                Rgb::new(140, 185, 205),
            ),
        ]
    };

    for (li, (base_frac, amp_frac, freq, base_col, rim_col)) in layers.iter().enumerate() {
        let base_y = horizon as f32 * base_frac;
        let lseed = seed.wrapping_add(li as u32 * 53 + 11);
        for x in 0..cols {
            let n = fbm2(x as f32 * freq + li as f32 * 4.7, 1.5, 3, lseed);
            let h = n.powf(if is_ice { 1.35 } else { 1.15 }) * horizon as f32 * amp_frac;
            let top = (base_y - h).max(1.0) as usize;
            let prev_n = fbm2(
                (x.saturating_sub(1)) as f32 * freq + li as f32 * 4.7,
                1.5,
                3,
                lseed,
            );
            let slope_up = n > prev_n;
            for y in top..horizon {
                let d = (y - top) as f32 / (horizon - top).max(1) as f32;
                let snow = (is_ice || is_lake) && d < 0.28;
                let ch = if y == top {
                    b'^'
                } else if snow {
                    if slope_up {
                        b'/'
                    } else {
                        b'\\'
                    }
                } else if d < 0.45 {
                    b'#'
                } else if d < 0.75 {
                    b'%'
                } else {
                    b':'
                };
                let col = if snow {
                    rim_col.shade(1.0 - d * 0.45)
                } else {
                    base_col.shade(0.96 - d * 0.5)
                };
                grid.set(x, y, ch, col);
            }
        }
    }

    // Shoreline pine forest for bergsee
    if is_lake {
        let tree_col = Rgb::new(22, 68, 58);
        for x in (1..cols).step_by(6) {
            let h = 3 + (hash2(x as i32, 3, seed) * 4.0) as isize;
            draw_pine_tree(
                grid,
                x as isize,
                horizon.saturating_sub(1) as isize,
                h,
                tree_col,
            );
        }
        reflect_water(
            grid,
            horizon,
            t,
            seed,
            Rgb::new(8, 22, 42),
            Rgb::new(42, 86, 132),
            0.82,
        );
    } else if is_ice {
        reflect_water(
            grid,
            horizon,
            t,
            seed,
            Rgb::new(6, 26, 52),
            Rgb::new(65, 148, 205),
            0.88,
        );
    } else if is_autumn {
        // Foreground autumn trees + falling leaves
        for x in (4..cols).step_by(11) {
            let th = 4 + (hash2(x as i32, 9, seed) * 5.0) as usize;
            let base = rows.saturating_sub(1);
            for k in 0..th {
                grid.set(x, base.saturating_sub(k), b'|', Rgb::new(88, 52, 36));
            }
            let cidx = (x / 11) % 3;
            let leaf_col = match cidx {
                0 => Rgb::new(225, 78, 35),
                1 => Rgb::new(245, 152, 38),
                _ => Rgb::new(255, 205, 58),
            };
            for dy in 0..4usize {
                for dx in -3isize..=3isize {
                    if dx * dx + (dy as isize - 1) * (dy as isize - 1) * 2 <= 9 {
                        grid.set_i(
                            x as isize + dx,
                            (base.saturating_sub(th) + dy) as isize,
                            if (dx + dy as isize) % 2 == 0 {
                                b'*'
                            } else {
                                b'@'
                            },
                            leaf_col.shade(0.75 + (3 - dy) as f32 * 0.08),
                        );
                    }
                }
            }
        }
        for i in 0..38 {
            let lx = ((hash2(i, 2, seed) * cols as f32 + t * 3.2 + (t + i as f32).sin() * 2.0)
                .rem_euclid(cols.max(1) as f32)) as usize;
            let ly = ((hash2(i, 6, seed) * rows as f32 + t * (1.8 + hash2(i, 8, seed) * 2.2))
                .rem_euclid(rows.max(1) as f32)) as usize;
            let col = if i % 3 == 0 {
                Rgb::new(245, 88, 42)
            } else if i % 3 == 1 {
                Rgb::new(255, 168, 48)
            } else {
                Rgb::new(255, 222, 85)
            };
            grid.set(lx, ly, if i % 2 == 0 { b'*' } else { b',' }, col);
        }
    } else {
        for i in 0..26 {
            let lx = ((hash2(i, 2, seed) * cols as f32 + t * 2.2).rem_euclid(cols.max(1) as f32))
                as usize;
            let ly = ((hash2(i, 6, seed) * rows as f32 + t * (1.2 + hash2(i, 8, seed) * 1.8))
                .rem_euclid(rows.max(1) as f32)) as usize;
            grid.set(lx, ly, b'.', Rgb::new(175, 215, 240));
        }
    }
}

fn render_sakura(grid: &mut CellGrid, _id: &str, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(17, 10, 24));
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = (rows * 3 / 4).max(8);

    // Moonlit twilight stars + soft rose moon
    draw_stars_and_meteors(grid, horizon, t * 0.6, seed, 0.012, true);
    draw_moon(
        grid,
        cols as f32 * 0.78,
        horizon as f32 * 0.28,
        (rows as f32 * 0.09).max(2.0),
        false,
        Rgb::new(255, 228, 236),
    );

    // Distant misty hills
    for x in 0..cols {
        let h = (fbm2(x as f32 * 0.06, 2.2, 2, seed) * horizon as f32 * 0.22) as usize;
        for y in horizon.saturating_sub(h)..horizon {
            grid.set(x, y, b':', Rgb::new(48, 30, 56));
        }
    }

    // Quiet reflective pond below the horizon
    reflect_water(
        grid,
        horizon,
        t,
        seed,
        Rgb::new(20, 12, 30),
        Rgb::new(82, 38, 68),
        0.72,
    );

    // Gnarled curving dark cherry trunk & reaching branches
    let trunk_base = (cols as f32 * 0.22) as isize;
    let bark = Rgb::new(86, 56, 52);
    let bark_dark = Rgb::new(58, 38, 36);
    for y in (rows / 3)..rows {
        let prog = (y - rows / 3) as f32 / (rows - rows / 3).max(1) as f32;
        let curve = ((1.0 - prog) * 4.0) as isize;
        let tx = trunk_base + curve;
        grid.set_i(tx, y as isize, b'/', bark);
        grid.set_i(tx + 1, y as isize, b'#', bark_dark);
        if prog > 0.45 {
            grid.set_i(tx + 2, y as isize, b'\\', bark);
        }
    }
    // Sweeping main bough reaching right
    let bough_y = rows as isize / 3;
    grid.draw_line(
        trunk_base + 4,
        bough_y + 1,
        (cols * 5 / 9) as isize,
        bough_y - 3,
        b'/',
        bark,
    );
    grid.draw_line(
        trunk_base + 4,
        bough_y + 2,
        (cols * 4 / 7) as isize,
        bough_y,
        b'-',
        bark_dark,
    );
    grid.draw_line(
        trunk_base + 1,
        bough_y + 2,
        trunk_base.saturating_sub(10),
        bough_y - 2,
        b'\\',
        bark,
    );

    // Lush layered blossom canopy (deep rose -> soft pink -> pale white highlights)
    let cx1 = cols as f32 * 0.28;
    let cy1 = rows as f32 * 0.25;
    let cx2 = cols as f32 * 0.48;
    let cy2 = rows as f32 * 0.21;
    let pal = [
        Rgb::new(215, 90, 148),
        Rgb::new(255, 145, 195),
        Rgb::new(255, 205, 228),
        Rgb::new(255, 240, 248),
    ];
    for y in 1..(rows / 2 + 3).min(rows) {
        for x in 0..(cols * 3 / 4).min(cols) {
            let d1 = ((x as f32 - cx1) / (cols as f32 * 0.24)).powi(2)
                + ((y as f32 - cy1) / (rows as f32 * 0.21)).powi(2);
            let d2 = ((x as f32 - cx2) / (cols as f32 * 0.19)).powi(2)
                + ((y as f32 - cy2) / (rows as f32 * 0.16)).powi(2);
            let d = d1.min(d2);
            let n = hash2(x as i32, y as i32, seed);
            if d < 1.0 && n > 0.26 + d * 0.38 {
                let light = (1.0 - d * 0.65 + n * 0.25).clamp(0.0, 1.0);
                let ch = if d < 0.35 && n > 0.55 {
                    b'@'
                } else if n > 0.45 {
                    b'*'
                } else if n > 0.3 {
                    b'o'
                } else {
                    b','
                };
                grid.set(x, y, ch, gradient(&pal, light));
            }
        }
    }

    // Drifting swirling sakura petals
    let wind = if mouse.inside {
        (mouse.x - 0.5) * 16.0
    } else {
        5.5
    };
    for i in 0..64 {
        let sway = (t * (1.8 + hash2(i, 7, seed) * 1.6) + i as f32 * 0.9).sin() * 2.4;
        let px = ((hash2(i, 1, seed) * cols as f32 + t * wind + sway)
            .rem_euclid(cols.max(1) as f32)) as usize;
        let py = ((hash2(i, 4, seed) * rows as f32 + t * (2.0 + hash2(i, 9, seed) * 2.5))
            .rem_euclid(rows.max(1) as f32)) as usize;
        let ch = if i % 3 == 0 {
            b'*'
        } else if i % 3 == 1 {
            b','
        } else {
            b'.'
        };
        let col = if i % 4 == 0 {
            Rgb::new(255, 228, 240)
        } else {
            Rgb::new(255, 155, 205)
        };
        grid.set(px, py, ch, col);
    }
}

fn render_aurora(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(3, 7, 17));
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = (rows * 2 / 3).max(8);

    // 1. Multi-magnitude twinkling starfield with occasional shooting stars
    draw_stars_and_meteors(grid, horizon.saturating_sub(2), t, seed, 0.017, true);

    // 2. Vertical aurora curtain ribbons: bright green-cyan lower edge fading up into violet/magenta
    let aurora_pal = [
        Rgb::new(35, 255, 175), // Vivid lower curtain edge
        Rgb::new(28, 215, 205), // Teal / cyan mid-lower
        Rgb::new(98, 125, 255), // Electric indigo mid-upper
        Rgb::new(195, 78, 255), // Shimmering violet/magenta top
    ];

    let curtain_count = 2usize;
    for c in 0..curtain_count {
        let cf = c as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let wave1 = (fx * (5.5 + cf * 2.8) + t * (0.48 - cf * 0.12) + cf * 2.1).sin();
            let wave2 = (fx * (11.0 + cf * 3.5) - t * (0.35 + cf * 0.08) + cf * 1.4).cos();
            let base_frac = 0.42 + cf * 0.12 + wave1 * 0.08 + wave2 * 0.04;
            let lower_y = (horizon as f32 * base_frac).clamp(2.0, (horizon - 3) as f32) as usize;
            let curtain_h = ((horizon as f32 * (0.34 - cf * 0.07))
                * (0.65 + 0.35 * (fx * 8.0 + t * 0.65 + cf).sin()))
            .max(4.0) as usize;
            let ray_pulse = 0.55 + 0.45 * (fx * 28.0 + t * 1.8 + cf * 3.2).sin();
            let ray_fine = 0.65 + 0.35 * (fx * 61.0 - t * 2.4).cos();
            let intensity = (ray_pulse * ray_fine).clamp(0.15, 1.0);

            for k in 0..curtain_h {
                if lower_y < k {
                    break;
                }
                let y = lower_y - k;
                let h_frac = k as f32 / curtain_h.max(1) as f32; // 0 = bright lower edge, 1 = top fade
                let edge_boost = if k == 0 {
                    1.0
                } else if k == 1 {
                    0.92
                } else {
                    (1.0 - h_frac).powf(0.9)
                };
                let b = (edge_boost * intensity).clamp(0.0, 1.0);
                if b > 0.14 {
                    let ch = if k == 0 && b > 0.55 {
                        b'%'
                    } else if b > 0.72 {
                        b'|'
                    } else if b > 0.48 {
                        b':'
                    } else if b > 0.28 {
                        b';'
                    } else {
                        b'.'
                    };
                    let col = gradient(&aurora_pal, h_frac).shade(0.32 + b * 0.78);
                    let alpha = (b * 0.92).clamp(0.12, 0.95);
                    if c == 0 {
                        grid.blend_set(x, y, ch, col, alpha);
                    } else {
                        grid.blend_set(x, y, ch, col, alpha * 0.78);
                    }
                }
            }
        }
    }

    // 3. Distant jagged mountain silhouettes with subtle aurora-lit rim
    let mtn_base = Rgb::new(10, 16, 28);
    let mtn_rim = Rgb::new(62, 165, 152);
    for x in 0..cols {
        let n = fbm2(x as f32 * 0.068, 2.5, 3, seed.wrapping_add(13));
        let h = (n.powf(1.2) * horizon as f32 * 0.28) as usize;
        let top = horizon.saturating_sub(h);
        for y in top..horizon {
            let d = (y - top) as f32 / (horizon - top).max(1) as f32;
            let ch = if y == top {
                b'^'
            } else if d < 0.28 {
                b'/'
            } else {
                b'#'
            };
            let col = if y == top {
                mtn_rim
            } else {
                mtn_base.shade(0.85 - d * 0.35)
            };
            grid.set(x, y, ch, col);
        }
    }

    // 4. Pine tree silhouettes framing left and right shores
    let pine_col = Rgb::new(12, 34, 34);
    for i in 0..9 {
        let lx = (i * 4 + (hash2(i as i32, 3, seed) * 2.0) as usize).min(cols / 3);
        let lh = 3 + (hash2(i as i32, 7, seed) * 5.0) as isize;
        draw_pine_tree(
            grid,
            lx as isize,
            horizon.saturating_sub(1) as isize,
            lh,
            pine_col,
        );

        let rx = cols.saturating_sub(1 + i * 4 + (hash2(i as i32, 11, seed) * 2.0) as usize);
        if rx > cols * 2 / 3 {
            let rh = 3 + (hash2(i as i32, 13, seed) * 5.0) as isize;
            draw_pine_tree(
                grid,
                rx as isize,
                horizon.saturating_sub(1) as isize,
                rh,
                pine_col,
            );
        }
    }

    // 5. Shimmering dark alpine lake reflecting aurora ribbons, stars & treeline
    reflect_water(
        grid,
        horizon,
        t,
        seed,
        Rgb::new(4, 12, 24),
        Rgb::new(22, 68, 76),
        0.92,
    );
}

fn render_desert(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let caravan = id == "karawane";
    grid.clear(if caravan {
        Rgb::new(10, 12, 26)
    } else {
        Rgb::new(26, 12, 8)
    });
    let cols = grid.cols;
    let rows = grid.rows;

    // Sky stars + crescent moon (caravan) or desert sun
    if caravan {
        draw_stars_and_meteors(grid, rows / 2, t, seed, 0.016, true);
        draw_moon(
            grid,
            cols as f32 * 0.76,
            rows as f32 * 0.22,
            (rows as f32 * 0.1).max(2.2),
            true,
            Rgb::new(252, 242, 212),
        );
    } else {
        draw_stars_and_meteors(grid, rows / 3, t, seed, 0.012, false);
        draw_sun_glow(
            grid,
            cols as f32 * 0.5,
            rows as f32 * 0.42,
            (rows as f32 * 0.14).max(3.0),
            Rgb::new(255, 232, 120),
            Rgb::new(255, 118, 45),
            rows * 3 / 5,
            false,
            t,
        );
    }

    let pal = if caravan {
        [
            Rgb::new(56, 46, 62),
            Rgb::new(98, 74, 62),
            Rgb::new(155, 116, 82),
        ]
    } else {
        [
            Rgb::new(135, 62, 24),
            Rgb::new(215, 128, 54),
            Rgb::new(252, 198, 115),
        ]
    };

    for (layer, &col) in pal.iter().enumerate() {
        let base_y = rows as f32 * (0.48 + layer as f32 * 0.15);
        for x in 0..cols {
            let dune = ((x as f32 * 0.08 + t * 0.08 * (layer + 1) as f32 + layer as f32 * 2.1)
                .sin())
                * 3.2
                + ((x as f32 * 0.03 + layer as f32).cos()) * 1.8;
            let y0 = (base_y + dune) as usize;
            for y in y0..rows {
                let depth = (y - y0) as f32 / (rows - y0).max(1) as f32;
                let ch = if y == y0 {
                    b'~'
                } else if depth < 0.28 {
                    b':'
                } else {
                    b'.'
                };
                grid.set(x, y, ch, col.shade((0.95 - depth * 0.55).clamp(0.28, 1.0)));
            }
        }
    }

    // Silhouetted camel caravan crossing the middle dune crest
    if caravan && cols > 24 && rows > 12 {
        let camel_x_base = ((t * 2.6) as isize) % (cols as isize + 28) - 24;
        let silhouette = Rgb::new(18, 14, 24);
        let sprite = ["  __   ", " /  \\o ", "/|__|\\\\", " |  |  "];
        for c in 0..4 {
            let cx = camel_x_base + c * 9;
            let dune_y = (rows as f32 * 0.63
                + ((cx as f32 * 0.08 + t * 0.16 + 2.1).sin()) * 3.2
                + ((cx as f32 * 0.03 + 1.0).cos()) * 1.8) as isize;
            for (ry, line) in sprite.iter().enumerate() {
                for (rx, ch) in line.bytes().enumerate() {
                    if ch != b' ' {
                        grid.set_i(cx + rx as isize, dune_y - 4 + ry as isize, ch, silhouette);
                    }
                }
            }
        }
    }
}

fn render_volcano(grid: &mut CellGrid, _id: &str, t: f32, seed: u32) {
    grid.clear(Rgb::new(16, 6, 8));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols / 2;
    let crater_y = (rows * 2 / 5).max(5);

    draw_stars_and_meteors(grid, crater_y, t * 0.5, seed, 0.008, false);

    // Billowing ash plume backlit by glowing crater
    for i in 0..55 {
        let p = (hash2(i, 1, seed) + t * 0.18).fract();
        let px = cx as f32 + (hash2(i, 4, seed) - 0.5) * (8.0 + p * cols as f32 * 0.55) + p * 8.0;
        let py = crater_y as f32 - p * crater_y as f32 * 0.95;
        let col = Rgb::new(195, 72, 28).lerp(Rgb::new(42, 30, 34), (p * 1.25).clamp(0.0, 1.0));
        grid.blend_set_i(
            px as isize,
            py as isize,
            if p < 0.4 { b'#' } else { b':' },
            col,
            0.65,
        );
    }

    // Volcanic caldera cone with glowing lava veins
    for y in crater_y..rows {
        let dy = y - crater_y;
        let spread = (dy as f32 * 1.55) as usize + 4;
        let left = cx.saturating_sub(spread);
        let right = (cx + spread).min(cols.saturating_sub(1));
        for x in left..=right {
            let edge = x == left || x == right;
            let rel_x = (x as isize - cx as isize) as f32;
            let vein1 = (rel_x + (dy as f32 * 0.35 + (dy as f32 * 0.4).sin() * 2.0)).abs() < 1.3;
            let vein2 = (rel_x - (dy as f32 * 0.55 + (dy as f32 * 0.3).cos() * 2.0)).abs() < 1.2;
            if y == crater_y {
                let glow = 0.65 + 0.35 * (t * 5.0 + x as f32).sin();
                grid.set(x, y, b'~', Rgb::new(255, 225, 95).shade(glow));
            } else if vein1 || vein2 {
                let pulse = 0.6 + 0.4 * (t * 4.2 - dy as f32 * 0.45).sin();
                grid.set(
                    x,
                    y,
                    if pulse > 0.75 { b'#' } else { b'%' },
                    Rgb::new(255, 95, 22).lerp(Rgb::new(255, 230, 105), pulse),
                );
            } else if edge {
                grid.set(
                    x,
                    y,
                    if x < cx { b'/' } else { b'\\' },
                    Rgb::new(88, 42, 34),
                );
            } else {
                let shade = (0.4 + (1.0 - dy as f32 / (rows - crater_y).max(1) as f32) * 0.45)
                    .clamp(0.22, 0.9);
                grid.set(
                    x,
                    y,
                    if (x + y) % 3 == 0 { b'#' } else { b':' },
                    Rgb::new(56, 32, 32).shade(shade),
                );
            }
        }
    }

    // Incandescent erupting lava bombs & sparks with parabolic arcs
    for i in 0..75 {
        let p = (hash2(i, 3, seed) + t * (0.48 + hash2(i, 5, seed) * 0.42)).fract();
        let vx = (hash2(i, 9, seed) - 0.5) * 38.0;
        let ex = cx as isize + (vx * p) as isize;
        let ey = (crater_y as f32 - p * (1.0 - p * 0.78) * rows as f32 * 0.62) as isize;
        let c = Rgb::new(255, 245, 160).lerp(Rgb::new(235, 48, 18), p);
        grid.set_i(
            ex,
            ey,
            if p < 0.28 {
                b'@'
            } else if p < 0.65 {
                b'*'
            } else {
                b'.'
            },
            c,
        );
    }
}

fn render_snow_cabin(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(5, 10, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    let ground = (rows * 3 / 4).max(8);

    draw_stars_and_meteors(grid, ground, t * 0.6, seed, 0.015, true);
    draw_moon(
        grid,
        cols as f32 * 0.8,
        rows as f32 * 0.18,
        (rows as f32 * 0.09).max(2.0),
        false,
        Rgb::new(225, 238, 255),
    );

    // Distant snowy peaks
    for x in 0..cols {
        let h = (fbm2(x as f32 * 0.06, 1.8, 3, seed) * ground as f32 * 0.34) as usize;
        let top = ground.saturating_sub(h);
        for y in top..ground {
            let d = (y - top) as f32 / (ground - top).max(1) as f32;
            grid.set(
                x,
                y,
                if y == top { b'^' } else { b':' },
                if d < 0.3 {
                    Rgb::new(195, 218, 248)
                } else {
                    Rgb::new(42, 62, 96)
                },
            );
        }
    }

    // Forest silhouette flanking cabin
    for x in (2..cols).step_by(7) {
        if x.abs_diff(cols / 2) > 9 {
            let h = 4 + (hash2(x as i32, 4, seed) * 5.0) as isize;
            draw_pine_tree(
                grid,
                x as isize,
                ground.saturating_sub(1) as isize,
                h,
                Rgb::new(28, 62, 72),
            );
        }
    }

    // Snowy ground with warm window glow pool
    let cx = cols / 2;
    for y in ground..rows {
        for x in 0..cols {
            let d = (x as f32 - cx as f32).abs();
            let glow = (-(d * d) / 48.0).exp()
                * (1.0 - (y - ground) as f32 / (rows - ground).max(1) as f32);
            let ch = if y == ground {
                b'_'
            } else if (x + y) % 5 == 0 {
                b','
            } else {
                b'.'
            };
            let col = Rgb::new(190, 215, 245)
                .lerp(Rgb::new(255, 198, 105), (glow * 0.78).clamp(0.0, 0.8));
            grid.set(x, y, ch, col.shade(0.72 + glow * 0.25));
        }
    }

    // Cozy log cabin with snowy roof, chimney smoke & warm glowing windows
    let cabin = [
        "       /\\       ",
        "      /  \\  []  ",
        "     /~~~~\\ ||  ",
        "    /______\\||  ",
        "   | []  [] |   ",
        "   |   __   |   ",
        "   |__|  |__|   ",
    ];
    let top_y = ground.saturating_sub(cabin.len() - 1);
    for (ry, line) in cabin.iter().enumerate() {
        for (rx, ch) in line.bytes().enumerate() {
            if ch != b' ' {
                let col = if ch == b'~' || ch == b'/' || ch == b'\\' {
                    Rgb::new(235, 244, 255)
                } else if ch == b'[' || ch == b']' {
                    if ry == 1 {
                        Rgb::new(145, 115, 105)
                    } else {
                        Rgb::new(255, 212, 105)
                    }
                } else {
                    Rgb::new(165, 118, 82)
                };
                grid.set(cx.saturating_sub(8) + rx, top_y + ry, ch, col);
            }
        }
    }
    // Rising chimney smoke curls
    for k in 1..6 {
        let sx = cx + 4 + ((t * 1.4 + k as f32 * 0.8).sin() * 1.6 + k as f32 * 0.6) as usize;
        if top_y >= k {
            grid.blend_set(
                sx,
                top_y - k,
                if k % 2 == 0 { b')' } else { b'(' },
                Rgb::new(185, 200, 222),
                0.7 - k as f32 * 0.1,
            );
        }
    }

    // Layered drifting snowfall (far dim + near bright)
    for i in 0..78 {
        let spd = if i % 3 == 0 { 4.2 } else { 2.3 };
        let sx = ((hash2(i, 2, seed) * cols as f32 + (t * 0.9 + i as f32).sin() * 2.4)
            .rem_euclid(cols.max(1) as f32)) as usize;
        let sy =
            ((hash2(i, 8, seed) * rows as f32 + t * spd).rem_euclid(rows.max(1) as f32)) as usize;
        let ch = if i % 3 == 0 { b'*' } else { b'.' };
        let bright = if i % 3 == 0 { 1.0 } else { 0.65 };
        grid.set(sx, sy, ch, Rgb::new(228, 240, 255).shade(bright));
    }
}

fn render_clouds(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let balloons = id == "heissluftballons";
    grid.clear(if balloons {
        Rgb::new(20, 24, 54)
    } else {
        Rgb::new(14, 28, 56)
    });
    let cols = grid.cols;
    let rows = grid.rows;

    // Warm sunrise sun & glow
    if balloons {
        draw_sun_glow(
            grid,
            cols as f32 * 0.5,
            rows as f32 * 0.68,
            (rows as f32 * 0.14).max(2.5),
            Rgb::new(255, 225, 118),
            Rgb::new(255, 110, 82),
            rows,
            false,
            t,
        );
    }

    // Layered drifting billowing clouds
    let ramp = b" .:-=+*#";
    let shift = if mouse.inside { mouse.x * 2.0 } else { 0.0 };
    for y in 0..rows {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let n = fbm2(
                x as f32 * 0.068 + t * 0.22 + shift,
                y as f32 * 0.14,
                3,
                seed,
            );
            if n > 0.49 {
                let f = ((n - 0.49) * 2.4).clamp(0.0, 1.0);
                let idx = ((f * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                let col = if balloons {
                    Rgb::new(145, 115, 155).lerp(Rgb::new(255, 215, 185), f * (0.45 + fy * 0.55))
                } else {
                    Rgb::new(135, 178, 228).lerp(Rgb::WHITE, f)
                };
                grid.set(x, y, ramp[idx], col);
            }
        }
    }

    // Detailed striped hot air balloons drifting at multiple depth scales
    if balloons {
        let specs: [(f32, f32, f32, Rgb, Rgb, bool); 4] = [
            (
                0.18,
                0.24,
                0.16,
                Rgb::new(255, 92, 95),
                Rgb::new(255, 218, 95),
                true,
            ),
            (
                0.76,
                0.30,
                0.14,
                Rgb::new(72, 205, 255),
                Rgb::new(255, 245, 225),
                true,
            ),
            (
                0.46,
                0.46,
                0.11,
                Rgb::new(255, 145, 65),
                Rgb::new(185, 85, 255),
                false,
            ),
            (
                0.62,
                0.18,
                0.09,
                Rgb::new(98, 225, 165),
                Rgb::new(255, 245, 180),
                false,
            ),
        ];
        for (i, (bx_f, by_f, spd, c1, c2, big)) in specs.iter().enumerate() {
            let bx = ((bx_f * cols as f32 + (t * spd * 18.0 + i as f32 * 11.0).sin() * 6.0)
                .rem_euclid(cols.max(1) as f32)) as isize;
            let by = ((by_f * rows as f32 - t * spd * 7.5 + (t * 0.9 + i as f32).sin() * 1.4)
                .rem_euclid(rows.max(1) as f32)) as isize;
            if *big {
                let art = [
                    "  .--==--.  ",
                    " /##||##||\\ ",
                    "|###||##|||#",
                    " \\##||##||/ ",
                    "  \\__==__/  ",
                    "    \\  /    ",
                    "    [__]    ",
                ];
                for (ry, line) in art.iter().enumerate() {
                    for (rx, ch) in line.bytes().enumerate() {
                        if ch != b' ' {
                            let col = if ry >= 5 {
                                Rgb::new(185, 138, 86)
                            } else if ch == b'#' {
                                *c1
                            } else if ch == b'|' {
                                *c2
                            } else {
                                c1.lerp(*c2, 0.5)
                            };
                            grid.set_i(bx - 6 + rx as isize, by - 3 + ry as isize, ch, col);
                        }
                    }
                }
            } else {
                let art = [" .---. ", "/#|#|#\\", "\\__=__/", "  [_]  "];
                for (ry, line) in art.iter().enumerate() {
                    for (rx, ch) in line.bytes().enumerate() {
                        if ch != b' ' {
                            let col = if ry == 3 {
                                Rgb::new(175, 128, 78)
                            } else if ch == b'#' {
                                *c1
                            } else {
                                *c2
                            };
                            grid.set_i(bx - 3 + rx as isize, by - 2 + ry as isize, ch, col);
                        }
                    }
                }
            }
        }
    }
}

fn render_time_of_day(grid: &mut CellGrid, t: f32, seed: u32) {
    let hour = Local::now().hour() as f32 + Local::now().minute() as f32 / 60.0;
    let day_factor = ((hour - 6.0) / 12.0 * PI).sin().clamp(0.0, 1.0);
    let bg = Rgb::new(6, 10, 24).lerp(Rgb::new(28, 72, 130), day_factor);
    grid.clear(bg);
    render_landscape(grid, "bergsee", t, seed);
}

fn render_live_weather(grid: &mut CellGrid, live: &LiveData, t: f32, seed: u32) {
    grid.clear(Rgb::new(8, 16, 30));
    let cond = live.weather.condition.to_ascii_lowercase();
    if cond.contains("rain") || cond.contains("storm") {
        render_rain_window(grid, "regennacht", t, seed, &MouseState::default());
    } else if cond.contains("snow") {
        render_snow_cabin(grid, t, seed);
    } else {
        render_clouds(grid, "wolkenflug", t, seed, &MouseState::default());
    }
    grid.put_centered(
        1,
        &format!(
            "{}  {:.0}C  {}",
            live.weather.location, live.weather.temp_c, live.weather.condition
        ),
        Rgb::new(220, 240, 255),
    );
}

fn render_seasons(grid: &mut CellGrid, t: f32, seed: u32) {
    let month = Local::now().month();
    match month {
        3..=5 => render_sakura(grid, "kirschbluete", t, seed, &MouseState::default()),
        6..=8 => render_landscape(grid, "bambus", t, seed),
        9..=11 => render_landscape(grid, "herbstwald", t, seed),
        _ => render_snow_cabin(grid, t, seed),
    }
}

fn render_fire(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let candle = id == "kerze";
    grid.clear(if candle {
        Rgb::new(10, 6, 8)
    } else {
        Rgb::new(9, 4, 3)
    });
    let cols = grid.cols;
    let rows = grid.rows;
    let ramp = b" .:-=+*#%@";
    let pal = [
        Rgb::new(125, 16, 4),
        Rgb::new(255, 82, 16),
        Rgb::new(255, 192, 48),
        Rgb::new(255, 248, 200),
    ];
    let cx = cols as f32 * 0.5;
    let wind = if mouse.inside {
        (mouse.x - 0.5) * 4.5
    } else {
        (t * 1.1).sin() * 0.8
    };

    if candle {
        let base_y = (rows * 3 / 5).max(8);
        let flame_h = (rows as f32 * 0.28).max(5.0);
        // Soft radial warm candlelight halo
        for y in 0..rows {
            for x in 0..cols {
                let dx = (x as f32 - cx) * 0.55;
                let dy = y as f32 - (base_y as f32 - flame_h * 0.45);
                let d2 = dx * dx + dy * dy;
                if d2 < 240.0 {
                    let g = (-(d2 / 95.0)).exp() * 0.42;
                    if g > 0.08 {
                        grid.blend_set(x, y, b'.', Rgb::new(255, 175, 78), g);
                    }
                }
            }
        }
        // Candle body with melted wax rim
        let cw = 7usize;
        let left = (cx as usize).saturating_sub(cw / 2);
        for y in base_y..rows {
            for x in left..(left + cw).min(cols) {
                let edge = x == left || x + 1 == left + cw;
                let shade = if edge {
                    0.72
                } else {
                    0.96 - ((x - left) as f32 / cw as f32) * 0.18
                };
                let ch = if y == base_y {
                    b'~'
                } else if edge {
                    b'|'
                } else {
                    b'#'
                };
                grid.set(x, y, ch, Rgb::new(242, 226, 198).shade(shade));
            }
        }
        // Wick
        if base_y >= 1 {
            grid.set(cx as usize, base_y - 1, b'|', Rgb::new(72, 52, 42));
        }
        // Teardrop flickering flame
        for y in (base_y.saturating_sub(flame_h as usize + 1))..base_y.saturating_sub(1) {
            let fy = ((base_y - 1 - y) as f32 / flame_h).clamp(0.0, 1.0);
            let width = ((1.0 - fy).sqrt() * fy.powf(0.28) * 4.2).max(0.6);
            let sway = wind * fy * fy * 0.9 + (t * 6.5 + fy * 4.0).sin() * fy * 0.65;
            for x in 0..cols {
                let dx = (x as f32 - (cx + sway)).abs();
                if dx <= width {
                    let core = (1.0 - dx / width).clamp(0.0, 1.0) * (1.0 - fy * 0.55);
                    let ch = if core > 0.72 {
                        b'@'
                    } else if core > 0.45 {
                        b'#'
                    } else {
                        b'*'
                    };
                    grid.set(x, y, ch, gradient(&pal, (core * 1.15).clamp(0.0, 1.0)));
                }
            }
        }
    } else {
        let base_y = rows.saturating_sub(4);
        let half_w = (cols as f32 * 0.25).max(9.0);
        // Subtle warm firelight ambient glow
        for y in 0..base_y {
            let fy = y as f32 / base_y.max(1) as f32;
            for x in 0..cols {
                let dx = (x as f32 - cx) / (half_w * 2.1);
                let g = (-dx * dx * 2.2).exp() * fy * fy * 0.28;
                if g > 0.06 {
                    grid.blend_set(x, y, b'.', Rgb::new(255, 118, 35), g);
                }
            }
        }
        // Rich volumetric flickering flames
        for y in 0..base_y {
            let fy = 1.0 - y as f32 / base_y.max(1) as f32;
            for x in 0..cols {
                let dx = (x as f32 - (cx + wind * fy * 1.3)).abs()
                    / (half_w * (1.0 - fy * 0.55).max(0.25));
                if dx > 1.25 {
                    continue;
                }
                let n1 = fbm2(x as f32 * 0.16, y as f32 * 0.22 + t * 5.8, 2, seed);
                let n2 = fbm2(
                    x as f32 * 0.34 + 3.1,
                    y as f32 * 0.38 + t * 9.2,
                    2,
                    seed.wrapping_add(19),
                );
                let shape = (1.0 - fy * 1.08) * (1.0 - dx * 0.88);
                let intensity = (shape + (n1 - 0.45) * 0.85 + (n2 - 0.5) * 0.35).clamp(0.0, 1.0);
                if intensity > 0.18 {
                    let idx = ((intensity * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                    grid.set(x, y, ramp[idx], gradient(&pal, intensity));
                }
            }
        }
        // Rising glowing embers & sparks
        for i in 0..38 {
            let p = (hash2(i, 3, seed) + t * (0.45 + hash2(i, 5, seed) * 0.55)).fract();
            let ex = cx
                + (hash2(i, 7, seed) - 0.5) * half_w * 1.8
                + wind * p * 3.0
                + (t * 3.2 + i as f32).sin() * 2.2;
            let ey = base_y as f32 * (1.0 - p * 0.96);
            let col = Rgb::new(255, 232, 125).lerp(Rgb::new(235, 68, 18), p);
            grid.set_i(
                ex as isize,
                ey as isize,
                if p < 0.35 { b'*' } else { b'.' },
                col,
            );
        }
        // Glowing charred crossed log silhouette + pulsing coal bed
        let icx = cx as isize;
        let iby = base_y as isize;
        let log_col = Rgb::new(82, 46, 32);
        let coal_col = Rgb::new(255, 92, 22);
        grid.draw_line(icx - 10, iby + 2, icx + 4, iby, b'/', log_col);
        grid.draw_line(icx - 4, iby, icx + 10, iby + 2, b'\\', log_col);
        for dx in -8..=8 {
            let pulse = 0.55 + 0.45 * (t * 4.2 + dx as f32 * 0.9).sin();
            grid.set_i(
                icx + dx,
                iby + 1,
                if dx % 2 == 0 { b'=' } else { b'-' },
                coal_col.shade(pulse),
            );
        }
    }
}

fn render_fireworks(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(3, 4, 13));
    let cols = grid.cols;
    let rows = grid.rows;
    draw_stars_and_meteors(grid, rows * 3 / 4, t * 0.4, seed, 0.011, false);

    // Subtle distant city/horizon silhouette at bottom
    for x in 0..cols {
        let h = 1 + (hash2(x as i32 / 4, 9, seed) * 3.0) as usize;
        for y in rows.saturating_sub(h)..rows {
            grid.set(x, y, b'#', Rgb::new(14, 18, 30));
        }
    }

    let colors = [
        Rgb::new(255, 95, 145),
        Rgb::new(95, 235, 255),
        Rgb::new(255, 222, 85),
        Rgb::new(185, 120, 255),
        Rgb::new(95, 255, 165),
    ];
    for b in 0..5 {
        let cycle = t * 0.62 + b as f32 * 0.2;
        let phase = cycle.fract();
        let epoch = cycle.floor() as i32;
        let bx = if b == 0 && mouse.inside {
            mouse.x * cols as f32
        } else {
            (0.14 + hash2(b, epoch, seed) * 0.72) * cols as f32
        };
        let by = (0.18 + hash2(b + 5, epoch, seed) * 0.34) * rows as f32;
        let col = colors[(b as usize + epoch.unsigned_abs() as usize) % colors.len()];

        if phase < 0.22 {
            // Rising launch trail
            let lp = phase / 0.22;
            let ly = rows as f32 * (1.0 - lp) + by * lp;
            grid.set_i(bx as isize, ly as isize, b'*', Rgb::new(255, 235, 165));
            grid.set_i(
                bx as isize,
                ly as isize + 1,
                b'|',
                Rgb::new(255, 165, 85).shade(0.7),
            );
            grid.set_i(
                bx as isize,
                ly as isize + 2,
                b'.',
                Rgb::new(205, 115, 55).shade(0.45),
            );
        } else {
            let bp = (phase - 0.22) / 0.78;
            let rays = 28usize;
            for s in 0..rays {
                let a = s as f32 / rays as f32 * TAU;
                // Outer ring + inner ring
                for &(scale, ring_col) in &[(1.0f32, col), (0.55f32, col.lerp(Rgb::WHITE, 0.55))] {
                    let r = bp.sqrt() * (rows as f32 * 0.42) * scale;
                    let droop = bp * bp * 5.2;
                    let px = (bx + a.cos() * r * 1.65) as isize;
                    let py = (by + a.sin() * r * 0.88 + droop) as isize;
                    let ch = if bp < 0.22 {
                        b'@'
                    } else if bp < 0.58 {
                        b'*'
                    } else {
                        b'.'
                    };
                    grid.set_i(
                        px,
                        py,
                        ch,
                        ring_col.shade((1.0 - bp * 0.85).clamp(0.15, 1.0)),
                    );
                    // Trailing sparkle
                    if bp > 0.12 && bp < 0.8 {
                        let r_prev = (bp - 0.08).max(0.0).sqrt() * (rows as f32 * 0.42) * scale;
                        let tx = (bx + a.cos() * r_prev * 1.65) as isize;
                        let ty = (by + a.sin() * r_prev * 0.88 + droop * 0.82) as isize;
                        grid.blend_set_i(tx, ty, b'.', ring_col, (1.0 - bp) * 0.55);
                    }
                }
            }
        }
    }
}

fn render_thunderstorm(grid: &mut CellGrid, t: f32, seed: u32) {
    let flash = ((t * 3.1).sin() * (t * 7.3).cos())
        .powf(8.0)
        .clamp(0.0, 1.0);
    grid.clear(Rgb::new(5, 8, 18).lerp(Rgb::new(62, 78, 110), flash * 0.72));
    render_rain_window(grid, "regennacht", t, seed, &MouseState::default());

    // Brooding storm clouds at top
    let cloud_rows = (grid.rows / 4).max(3);
    for y in 0..cloud_rows {
        for x in 0..grid.cols {
            let n = fbm2(
                x as f32 * 0.09 + t * 0.22,
                y as f32 * 0.25,
                2,
                seed.wrapping_add(5),
            );
            if n > 0.42 {
                let c = Rgb::new(22, 28, 44).lerp(Rgb::new(115, 132, 165), flash * 0.75);
                grid.set(x, y, if n > 0.6 { b'#' } else { b':' }, c);
            }
        }
    }

    if flash > 0.22 {
        let mut bx = (hash2((t * 2.0) as i32, 1, seed) * grid.cols as f32 * 0.65
            + grid.cols as f32 * 0.17) as isize;
        let mut by = 1isize;
        let bolt_col = Rgb::new(235, 246, 255);
        for step in 0..grid.rows {
            let jitter = (hash2(step as i32, (t * 4.0) as i32, seed) - 0.5) * 4.8;
            let nx = bx + jitter as isize;
            let ny = by + 1;
            grid.draw_line(
                bx,
                by,
                nx,
                ny,
                if jitter > 0.0 { b'\\' } else { b'/' },
                bolt_col,
            );
            // Side fork
            if step == grid.rows / 4 || step == grid.rows / 2 {
                let dir = if step % 2 == 0 { 1 } else { -1 };
                grid.draw_line(nx, ny, nx + dir * 7, ny + 5, b'/', Rgb::new(165, 212, 255));
            }
            bx = nx;
            by = ny;
        }
    }
}

fn render_phoenix(grid: &mut CellGrid, t: f32, seed: u32) {
    render_fire(grid, "lagerfeuer", t * 0.85, seed, &MouseState::default());
    let cx = grid.cols as f32 * 0.5;
    let cy = grid.rows as f32 * 0.42 + (t * 2.4).sin() * 2.0;
    let flap = (t * 4.8).sin() * 5.0;
    for i in 1..14 {
        let fi = i as f32;
        let wy = cy - (fi * 0.12 * flap);
        grid.set_i(
            (cx - fi) as isize,
            wy as isize,
            b'\\',
            Rgb::new(255, 220, 110),
        );
        grid.set_i(
            (cx + fi) as isize,
            wy as isize,
            b'/',
            Rgb::new(255, 220, 110),
        );
    }
    grid.set_i(cx as isize, cy as isize, b'V', Rgb::WHITE);
}

fn render_dragon(grid: &mut CellGrid, id: &str, t: f32, _seed: u32) {
    let neon = id.contains("neon");
    grid.clear(if neon {
        Rgb::new(4, 6, 18)
    } else {
        Rgb::new(10, 6, 10)
    });
    let cols = grid.cols;
    let rows = grid.rows;
    let col = if neon {
        Rgb::new(70, 245, 255)
    } else {
        Rgb::new(255, 130, 55)
    };
    for i in 0..32 {
        let p = t * 1.4 - i as f32 * 0.18;
        let x = (cols as f32 * 0.5 + p.cos() * cols as f32 * 0.36) as isize;
        let y = (rows as f32 * 0.5 + (p * 1.7).sin() * rows as f32 * 0.28) as isize;
        let ch = if i == 0 {
            b'@'
        } else if i < 6 {
            b'#'
        } else if i < 20 {
            b'O'
        } else {
            b'o'
        };
        grid.set_i(x, y, ch, col.shade(1.0 - i as f32 * 0.02));
    }
}

// ---------------------------------------------------------------------------
// Math, Shader & Interactive Families
// ---------------------------------------------------------------------------

fn render_plasma(grid: &mut CellGrid, t: f32, _seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::BLACK);
    let ramp = b" .:-=+*#%@";
    let cols = grid.cols;
    let rows = grid.rows;
    let mx = if mouse.inside { mouse.x * 2.0 } else { 0.0 };
    for y in 0..rows {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let v1 = (fx * 9.0 + t * 1.2 + mx).sin();
            let v2 = (fy * 9.0 - t * 0.9).cos();
            let v3 = (fx * 6.0 + fy * 6.0 + t * 1.5).sin();
            let v = ((v1 + v2 + v3) / 3.0 * 0.5 + 0.5).clamp(0.0, 1.0);
            let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
            let r = (0.5 + 0.5 * (v * TAU + t).sin()) * 255.0;
            let g = (0.5 + 0.5 * (v * TAU + t + 2.1).sin()) * 255.0;
            let b = (0.5 + 0.5 * (v * TAU + t + 4.2).sin()) * 255.0;
            grid.set(x, y, ramp[idx], Rgb::new(r as u8, g as u8, b as u8));
        }
    }
}

fn render_lava_lamp(grid: &mut CellGrid, t: f32, _seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(14, 4, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    let blobs = [
        (
            0.5 + (t * 0.4).sin() * 0.12,
            0.3 + (t * 0.65).cos() * 0.25,
            0.24,
        ),
        (
            0.45 + (t * 0.55).cos() * 0.15,
            0.65 + (t * 0.42).sin() * 0.22,
            0.28,
        ),
        (
            if mouse.inside { mouse.x } else { 0.55 },
            if mouse.inside { mouse.y } else { 0.5 },
            0.20,
        ),
    ];
    let pal = [
        Rgb::new(180, 25, 95),
        Rgb::new(255, 115, 45),
        Rgb::new(255, 215, 95),
    ];
    for y in 0..rows {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let mut sum = 0.0f32;
            for &(bx, by, br) in &blobs {
                let d2 = (fx - bx).powi(2) * 1.8 + (fy - by).powi(2);
                sum += (br * br) / d2.max(0.008);
            }
            if sum > 0.72 {
                let v = ((sum - 0.72) * 0.6).clamp(0.0, 1.0);
                grid.set(x, y, if v > 0.6 { b'@' } else { b'O' }, gradient(&pal, v));
            }
        }
    }
}

fn render_kaleidoscope(grid: &mut CellGrid, t: f32, _seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(4, 3, 12));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let ramp = b" .:-=+*#%@";
    let shift = if mouse.inside { mouse.x * 3.0 } else { 0.0 };
    for y in 0..rows {
        for x in 0..cols {
            let dx = (x as f32 - cx) * 0.52;
            let dy = y as f32 - cy;
            let r = (dx * dx + dy * dy).sqrt() * 0.14;
            let a = (dy.atan2(dx).rem_euclid(PI / 4.0) - PI / 8.0).abs();
            let v = (0.5 + 0.5 * (r * 4.0 - t * 1.6 + shift).sin())
                * (0.5 + 0.5 * (a * 12.0 + t).cos());
            if v > 0.16 {
                let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                let col = Rgb::new(75, 225, 255)
                    .lerp(Rgb::new(255, 85, 210), (r * 0.5 + t * 0.2).fract());
                grid.set(x, y, ramp[idx], col.shade(0.45 + v * 0.65));
            }
        }
    }
}

fn render_liquid_metal(grid: &mut CellGrid, t: f32, _seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(8, 10, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let ramp = b" .,:;irsXA253hMHGS#9B&@";
    let mx = if mouse.inside { mouse.x } else { 0.5 };
    let my = if mouse.inside { mouse.y } else { 0.5 };
    for y in 0..rows {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let d = ((fx - mx).powi(2) + (fy - my).powi(2)).sqrt();
            let h = (d * 18.0 - t * 3.2).sin() * 0.5 + (fx * 10.0 + fy * 7.0 + t * 1.4).cos() * 0.5;
            let v = (h * 0.5 + 0.5).clamp(0.0, 1.0);
            let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
            let col = Rgb::new(90, 105, 130).lerp(Rgb::new(235, 244, 255), v * v);
            grid.set(x, y, ramp[idx], col);
        }
    }
}

fn render_magnetic_field(grid: &mut CellGrid, t: f32, _seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(4, 7, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let mx = if mouse.inside {
        mouse.x * cols as f32
    } else {
        cols as f32 * (0.5 + (t * 0.6).sin() * 0.25)
    };
    let my = if mouse.inside {
        mouse.y * rows as f32
    } else {
        rows as f32 * 0.5
    };
    for y in (0..rows).step_by(2) {
        for x in (0..cols).step_by(2) {
            let dx = mx - x as f32;
            let dy = (my - y as f32) * 1.8;
            let a = dy.atan2(dx);
            let ch = if a.cos().abs() > 0.85 {
                b'-'
            } else if a.sin().abs() > 0.85 {
                b'|'
            } else if (dx * dy) > 0.0 {
                b'\\'
            } else {
                b'/'
            };
            let dist = (dx * dx + dy * dy).sqrt() / cols.max(1) as f32;
            let col = Rgb::new(70, 215, 255).lerp(Rgb::new(255, 110, 195), dist.clamp(0.0, 1.0));
            grid.set(x, y, ch, col);
        }
    }
}

/// Classic shaded rotating 3D ASCII donut (`torus`), centered and zero-alloc.
fn render_torus(grid: &mut CellGrid, t: f32, mouse: &MouseState, zbuf: &mut Vec<f32>) {
    grid.clear(Rgb::new(3, 5, 11));
    let cols = grid.cols;
    let rows = grid.rows;
    if cols < 8 || rows < 6 {
        return;
    }
    let len = cols * rows;
    if zbuf.len() != len {
        zbuf.resize(len, 0.0);
    }
    zbuf.fill(0.0);

    let a = 0.55
        + t * 1.15
        + if mouse.inside {
            (mouse.y - 0.5) * 2.6
        } else {
            0.0
        };
    let b = t * 0.68
        + if mouse.inside {
            (mouse.x - 0.5) * 2.6
        } else {
            0.0
        };
    let (sin_a, cos_a) = a.sin_cos();
    let (sin_b, cos_b) = b.sin_cos();
    let lum_chars = b".,-~:;=!*#$@";

    // Maintain true circular aspect ratio (char cell height is ~1.85x width).
    let aspect_h = rows as f32;
    let aspect_w = cols as f32 * 0.54;
    let min_dim = aspect_h.min(aspect_w);
    let k1_y = min_dim * 0.78;
    let k1_x = k1_y * 1.85;
    let r1 = 1.0f32;
    let r2 = 2.05f32;
    let k2 = 5.4f32;

    let pal = [
        Rgb::new(56, 92, 205),
        Rgb::new(72, 185, 245),
        Rgb::new(248, 205, 132),
        Rgb::WHITE,
    ];

    let mut theta = 0.0f32;
    while theta < TAU {
        let (sin_t, cos_t) = theta.sin_cos();
        let circle_x = r2 + r1 * cos_t;
        let circle_y = r1 * sin_t;

        let mut phi = 0.0f32;
        while phi < TAU {
            let (sin_p, cos_p) = phi.sin_cos();

            let x = circle_x * (cos_b * cos_p + sin_a * sin_b * sin_p) - circle_y * cos_a * sin_b;
            let y = circle_x * (sin_b * cos_p - sin_a * cos_b * sin_p) + circle_y * cos_a * cos_b;
            let z = k2 + cos_a * circle_x * sin_p + circle_y * sin_a;
            let ooz = 1.0 / z;

            let xp = (cols as f32 * 0.5 + k1_x * ooz * x).round() as isize;
            let yp = (rows as f32 * 0.5 - k1_y * ooz * y).round() as isize;

            if xp >= 0 && yp >= 0 && (xp as usize) < cols && (yp as usize) < rows {
                let lum = cos_p * cos_t * sin_b - cos_a * cos_t * sin_p - sin_a * sin_t
                    + cos_b * (cos_a * sin_t - cos_t * sin_a * sin_p);
                let idx = yp as usize * cols + xp as usize;
                if ooz > zbuf[idx] {
                    zbuf[idx] = ooz;
                    let norm_l = (lum / 1.42).clamp(0.0, 1.0);
                    let spec = norm_l.powf(4.0);
                    let li =
                        ((norm_l * (lum_chars.len() - 1) as f32) as usize).min(lum_chars.len() - 1);
                    let col = gradient(&pal, (norm_l * 0.85 + spec * 0.15).clamp(0.0, 1.0));
                    grid.set(xp as usize, yp as usize, lum_chars[li], col);
                }
            }
            phi += 0.025;
        }
        theta += 0.055;
    }
}

fn render_gravity(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(3, 5, 12));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = if mouse.inside {
        mouse.x * cols as f32
    } else {
        cols as f32 * 0.5
    };
    let cy = if mouse.inside {
        mouse.y * rows as f32
    } else {
        rows as f32 * 0.5
    };
    grid.set_i(cx as isize, cy as isize, b'@', Rgb::new(255, 235, 165));
    for i in 0..70 {
        let r = 3.0 + hash2(i, 1, seed) * (rows as f32 * 0.65);
        let speed = 3.5 / r.max(2.0);
        let ang = hash2(i, 3, seed) * TAU + t * speed * 4.0;
        let x = (cx + ang.cos() * r * 1.7) as isize;
        let y = (cy + ang.sin() * r) as isize;
        let col = Rgb::new(90, 210, 255).lerp(Rgb::new(255, 130, 215), hash2(i, 7, seed));
        grid.set_i(x, y, if i % 5 == 0 { b'*' } else { b'.' }, col);
    }
}

fn render_ink(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(24, 24, 28));
    let cols = grid.cols;
    let rows = grid.rows;
    let ramp = b" .,:;+*%#@";
    let mx = if mouse.inside { mouse.x } else { 0.5 };
    let my = if mouse.inside { mouse.y } else { 0.5 };
    for y in 0..rows {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let n = fbm2(fx * 5.0 + t * 0.25, fy * 4.0 - t * 0.15, 3, seed);
            let d = ((fx - mx).powi(2) + (fy - my).powi(2)).sqrt();
            let v = (n - d * 0.55).clamp(0.0, 1.0);
            if v > 0.2 {
                let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], Rgb::new(205, 210, 220).shade(v));
            }
        }
    }
}

fn render_swarm(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let fireflies = id == "gluehwuermchen";
    grid.clear(if fireflies {
        Rgb::new(4, 10, 8)
    } else {
        Rgb::new(6, 8, 16)
    });
    let cols = grid.cols;
    let rows = grid.rows;
    let tx = if mouse.inside {
        mouse.x * cols as f32
    } else {
        cols as f32 * (0.5 + (t * 0.7).sin() * 0.3)
    };
    let ty = if mouse.inside {
        mouse.y * rows as f32
    } else {
        rows as f32 * (0.5 + (t * 1.1).cos() * 0.26)
    };
    for i in 0..46 {
        let a = hash2(i, 1, seed) * TAU + t * (0.8 + hash2(i, 4, seed) * 1.4);
        let r = 3.0 + (hash2(i, 8, seed) * 16.0) + (t * 2.0 + i as f32).sin() * 3.0;
        let bx = (tx + a.cos() * r * 1.4) as isize;
        let by = (ty + a.sin() * r * 0.75) as isize;
        let glow = 0.5 + 0.5 * (t * 4.0 + i as f32).sin();
        let col = if fireflies {
            Rgb::new(225, 255, 110).shade(0.45 + 0.55 * glow)
        } else {
            Rgb::new(115, 225, 255).lerp(Rgb::new(255, 130, 200), hash2(i, 2, seed))
        };
        let ch = if glow > 0.75 {
            b'*'
        } else if fireflies {
            b'.'
        } else {
            b'v'
        };
        grid.set_i(bx, by, ch, col);
    }
}

fn render_creature(grid: &mut CellGrid, id: &str, t: f32, _seed: u32, _mouse: &MouseState) {
    grid.clear(Rgb::new(5, 7, 15));
    let art: &[&str] = match id {
        "katze" => &[
            "   /\\_/\\   ",
            "  ( o.o )  ",
            "   > ^ <   ",
            "  /  |  \\  ",
            " (___^___) ",
        ],
        "neoneule" => &["   ,___,   ", "   [O.O]   ", "   /)__)   ", "   -\"-\"-   "],
        "neonspinne" => &["  /\\ /\\  ", " (  O  ) ", " /\\| |/\\ ", "/  V V  \\"],
        _ => &[
            "   ___     ",
            "  /o o\\__  ",
            "  \\___/  \\ ",
            "   / /\\ \\  ",
        ],
    };
    let col = if id.contains("neon") {
        Rgb::new(85, 245, 255)
    } else {
        Rgb::new(240, 205, 165)
    };
    let bob = (t * 2.0).sin().round() as isize;
    let start_y = (grid.rows as isize / 2 - art.len() as isize / 2 + bob).max(0) as usize;
    for (i, line) in art.iter().enumerate() {
        grid.put_centered(start_y + i, line, col);
    }
}

// ---------------------------------------------------------------------------
// City, Sci-Fi & Terminal Families
// ---------------------------------------------------------------------------

fn render_synthwave(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(12, 4, 28));
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = (rows / 2).max(6);
    let cx = cols as f32 * 0.5;
    let sun_r = (rows as f32 * 0.3).max(4.0);

    // 1. Starry twilight sky
    draw_stars_and_meteors(grid, horizon.saturating_sub(2), t * 0.5, seed, 0.014, true);

    // 2. Subtle horizon twilight glow band
    for y in horizon.saturating_sub(4)..horizon {
        let f = (y - horizon.saturating_sub(4)) as f32 / 4.0;
        for x in 0..cols {
            grid.blend_set(x, y, b':', Rgb::new(215, 55, 165), f * 0.35);
        }
    }

    // 3. Striped glowing retro sunset sun
    draw_sun_glow(
        grid,
        cx,
        horizon as f32 * 0.72,
        sun_r,
        Rgb::new(255, 232, 85),
        Rgb::new(255, 42, 148),
        horizon,
        true,
        t,
    );

    // 4. Silhouetted jagged mountain range along the horizon with neon rim
    for x in 0..cols {
        let n = fbm2(x as f32 * 0.09, 3.1, 3, seed.wrapping_add(17));
        let dist_center = ((x as f32 - cx).abs() / (cols as f32 * 0.45).max(1.0)).clamp(0.0, 1.0);
        let h = (n * horizon as f32 * 0.32 * (0.45 + dist_center * 0.9)) as usize;
        let top = horizon.saturating_sub(h);
        for y in top..horizon {
            let rim = y == top;
            let col = if rim {
                Rgb::new(255, 75, 215).lerp(Rgb::new(65, 235, 255), dist_center)
            } else {
                Rgb::new(16, 6, 30)
            };
            grid.set(x, y, if rim { b'^' } else { b'#' }, col);
        }
    }

    // 5. Crisp horizon line
    for x in 0..cols {
        grid.set(x, horizon, b'=', Rgb::new(255, 110, 225));
    }

    // 6. Perspective neon grid scrolling smoothly toward viewer
    for y in (horizon + 1)..rows {
        let depth = (y - horizon) as f32 / (rows - horizon).max(1) as f32;
        let z = 1.0 / depth.max(0.06);
        let line_hit = (z * 0.85 + t * 2.8).fract() < 0.16;
        for x in 0..cols {
            let dx = (x as f32 - cx) / depth.max(0.11);
            let grid_hit = (dx * 0.14).fract().abs() < 0.085;
            if line_hit || grid_hit {
                let col = Rgb::new(255, 65, 225).lerp(Rgb::new(65, 235, 255), depth);
                let ch = if line_hit && grid_hit {
                    b'+'
                } else if line_hit {
                    b'-'
                } else {
                    b':'
                };
                grid.set(x, y, ch, col.shade(0.45 + depth * 0.6));
            }
        }
    }
}

fn render_cyberpunk(grid: &mut CellGrid, _id: &str, t: f32, seed: u32, _mouse: &MouseState) {
    grid.clear(Rgb::new(6, 4, 16));
    let cols = grid.cols;
    let rows = grid.rows;

    // Subtle twilight smog + stars above city
    draw_stars_and_meteors(grid, rows / 2, t * 0.4, seed, 0.01, false);
    for y in (rows / 4)..(rows * 2 / 3) {
        let f = (y - rows / 4) as f32 / (rows / 2).max(1) as f32;
        for x in 0..cols {
            if (x + y) % 4 == 0 {
                grid.blend_set(
                    x,
                    y,
                    b'.',
                    Rgb::new(110, 38, 125),
                    (1.0 - (f - 0.5).abs() * 2.0) * 0.18,
                );
            }
        }
    }

    // Far silhouette skyline layer
    let mut fx = 0usize;
    let mut fi = 0i32;
    while fx < cols {
        let w = 5 + (hash2(fi, 11, seed.wrapping_add(7)) * 7.0) as usize;
        let h = (rows as f32 * (0.34 + hash2(fi, 13, seed.wrapping_add(7)) * 0.46)) as usize;
        let top = rows.saturating_sub(h);
        for yy in top..rows {
            for xx in fx..(fx + w).min(cols) {
                grid.set(xx, yy, b':', Rgb::new(22, 16, 42));
            }
        }
        fx += w;
        fi += 1;
    }

    // Foreground detailed skyscrapers with spires, lit window grids & neon signs
    let mut x = 0usize;
    let mut b_idx = 0i32;
    while x < cols {
        let w = 5 + (hash2(b_idx, 1, seed) * 6.0) as usize;
        let h = (rows as f32 * (0.28 + hash2(b_idx, 2, seed) * 0.52)) as usize;
        let top = rows.saturating_sub(h);
        let accent = match b_idx % 3 {
            0 => Rgb::new(255, 62, 200),
            1 => Rgb::new(55, 238, 255),
            _ => Rgb::new(255, 196, 82),
        };
        // Antenna spire with blinking aviation light
        if b_idx % 2 == 0 && top >= 3 {
            let sx = (x + w / 2).min(cols.saturating_sub(1));
            for sy in (top - 3)..top {
                grid.set(sx, sy, b'|', Rgb::new(82, 72, 110));
            }
            if (t * 2.5 + b_idx as f32).sin() > 0.2 {
                grid.set(sx, top - 3, b'*', Rgb::new(255, 65, 85));
            }
        }
        for yy in top..rows {
            for xx in x..(x + w).min(cols) {
                let win = (xx - x) % 2 == 1 && (yy - top) % 2 == 1;
                if yy == top {
                    grid.set(xx, yy, b'_', accent.shade(0.6));
                } else if win {
                    let lit = hash2(xx as i32, yy as i32 + (t * 0.35) as i32, seed);
                    if lit > 0.52 {
                        let wc = if lit > 0.85 {
                            accent
                        } else {
                            Rgb::new(255, 224, 145)
                        };
                        grid.set(xx, yy, b'#', wc);
                    } else {
                        grid.set(xx, yy, b'.', Rgb::new(32, 24, 52));
                    }
                } else {
                    grid.set(xx, yy, b'|', Rgb::new(28, 20, 44));
                }
            }
        }
        // Subtle vertical neon sign bar on side of taller towers
        if h > rows / 2 && x + 1 < cols && top + 4 < rows {
            for sy in (top + 2)..(top + 6).min(rows) {
                grid.set(x, sy, b']', accent.lerp(Rgb::WHITE, 0.25));
            }
        }
        x += w + 1;
        b_idx += 1;
    }

    // Light diagonal neon rain streaks across the city
    for i in 0..34 {
        let rx =
            ((hash2(i, 4, seed) * cols as f32 - t * 3.5).rem_euclid(cols.max(1) as f32)) as usize;
        let ry =
            ((hash2(i, 8, seed) * rows as f32 + t * 14.0).rem_euclid(rows.max(1) as f32)) as usize;
        grid.blend_set(rx, ry, b'/', Rgb::new(145, 215, 255), 0.42);
    }
}

fn render_train(grid: &mut CellGrid, _id: &str, t: f32, seed: u32) {
    grid.clear(Rgb::new(6, 9, 18));
    let cols = grid.cols;
    let rows = grid.rows;
    let track_y = rows * 2 / 3;
    for y in 0..track_y {
        let star_x = ((hash2(y as i32, 3, seed) * cols as f32 - t * 2.0)
            .rem_euclid(cols.max(1) as f32)) as usize;
        grid.set(star_x, y, b'.', Rgb::new(150, 180, 225).shade(0.6));
    }
    for x in 0..cols {
        grid.set(x, track_y, b'=', Rgb::new(90, 110, 140));
    }
    let tx = ((t * 16.0) as usize) % (cols + 26);
    let start = tx as isize - 26;
    for k in 0..24 {
        let px = start + k;
        let ch = if k == 23 {
            b'>'
        } else if k % 4 == 0 {
            b'|'
        } else {
            b'['
        };
        grid.set_i(
            px,
            track_y as isize - 1,
            if k % 3 == 1 { b'o' } else { b'#' },
            Rgb::new(255, 215, 110),
        );
        grid.set_i(px, track_y as isize - 2, ch, Rgb::new(170, 200, 235));
    }
}

fn render_lighthouse(grid: &mut CellGrid, _id: &str, t: f32, seed: u32) {
    grid.clear(Rgb::new(4, 10, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    let lx = cols / 4;
    let ly = rows / 3;
    let beam_ang = (t * 0.9).sin() * 0.35;
    for y in 0..rows {
        for x in lx..cols {
            let dx = (x - lx) as f32;
            let dy = y as f32 - ly as f32;
            let a = dy.atan2(dx.max(1.0));
            if (a - beam_ang).abs() < 0.14 {
                let fade = (1.0 - dx / cols.max(1) as f32).clamp(0.0, 1.0);
                grid.set(x, y, b'=', Rgb::new(255, 240, 165).shade(fade));
            }
        }
    }
    for y in ly..(rows * 4 / 5) {
        grid.put_str(lx.saturating_sub(1), y, "||", Rgb::new(220, 220, 225));
    }
    grid.put_str(lx.saturating_sub(1), ly, "[]", Rgb::new(255, 235, 120));
    for y in (rows * 4 / 5)..rows {
        for x in 0..cols {
            let w = (x as f32 * 0.25 + t * 2.5 + hash2(x as i32, y as i32, seed)).sin();
            grid.set(
                x,
                y,
                if w > 0.3 { b'~' } else { b'-' },
                Rgb::new(45, 115, 175),
            );
        }
    }
}

fn render_rain_window(grid: &mut CellGrid, _id: &str, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(7, 11, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    let wind = if mouse.inside {
        (mouse.x - 0.5) * 6.0
    } else {
        1.2
    };

    // Soft distant city bokeh lights blurred behind the glass
    for i in 0..10 {
        let bx = hash2(i, 3, seed) * cols as f32;
        let by = rows as f32 * (0.45 + hash2(i, 7, seed) * 0.45);
        let bc = match i % 3 {
            0 => Rgb::new(255, 195, 105),
            1 => Rgb::new(95, 195, 255),
            _ => Rgb::new(255, 115, 185),
        };
        grid.blend_set_i(bx as isize, by as isize, b'o', bc, 0.28);
        grid.blend_set_i(bx as isize + 1, by as isize, b'.', bc, 0.22);
    }

    // Two depth layers of diagonal rain streaks
    for x in 0..cols {
        let h = hash2(x as i32, 9, seed);
        if h < 0.52 {
            continue;
        }
        let speed = 10.0 + h * 18.0;
        let len = 3 + (h * 6.0) as usize;
        let head = ((t * speed + h * rows as f32 * 4.0) as usize) % (rows + len + 4);
        for k in 0..len {
            if head >= k {
                let y = head - k;
                if y < rows {
                    let rx = (x as isize + (k as f32 * wind * 0.16) as isize)
                        .clamp(0, cols.saturating_sub(1) as isize)
                        as usize;
                    let fade = 1.0 - k as f32 / len as f32;
                    let ch = if k == 0 {
                        b'|'
                    } else if wind.abs() > 2.2 {
                        b'/'
                    } else {
                        b'.'
                    };
                    grid.set(rx, y, ch, Rgb::new(135, 202, 255).shade(0.28 + 0.72 * fade));
                }
            }
        }
    }
    // Bottom splash ripples
    for x in 0..cols {
        if hash2(x as i32, (t * 8.0) as i32, seed.wrapping_add(13)) > 0.9 {
            grid.set(x, rows.saturating_sub(1), b'~', Rgb::new(155, 212, 255));
        }
    }
}

fn render_terminal_family(
    grid: &mut CellGrid,
    kind: SceneKind,
    _id: &str,
    t: f32,
    _seed: u32,
    live: &LiveData,
) {
    grid.clear(Rgb::new(5, 9, 8));
    let cols = grid.cols;
    let rows = grid.rows;
    let lines: &[&str] = match kind {
        SceneKind::CodeEditor => &[
            "pub fn render_frame(grid: &mut CellGrid, t: f32) {",
            "    let cols = grid.cols;",
            "    let rows = grid.rows;",
            "    for y in 0..rows {",
            "        for x in 0..cols {",
            "            let v = fbm2(x as f32 * 0.1, y as f32 * 0.1 + t, 3, 42);",
            "            grid.set(x, y, ramp(v), palette(v));",
            "        }",
            "    }",
            "}",
        ],
        SceneKind::Boot => &[
            "[OK] BIOS POST complete",
            "[OK] Memory map verified (zero-copy ring active)",
            "[OK] Pure Rust glyph atlas 8x12 baked (95 glyphs)",
            "[OK] Loading 118 procedural ASCII wallpapers",
            "[OK] Direct3D/wgpu backend ready",
            "[OK] HaemoASCII desktop host online",
        ],
        SceneKind::Processes => &[
            "PID   NAME              CPU%   MEM%   STATE",
            "1024  haemo-engine       1.2    0.8   RUNNING",
            "1088  ascii-renderer     2.4    1.1   RUNNING",
            "1102  tray-host          0.1    0.2   SLEEP",
            "1140  audio-capture      0.4    0.3   RUNNING",
            "1205  weather-sync       0.0    0.1   IDLE",
        ],
        _ => &[
            "$ haemoascii --status",
            "engine: pure-rust stable | webview2: disabled",
            "catalog: 118 wallpapers across 13 categories",
            "font-atlas: built-in 8x12 R8 (no external assets)",
            "tiles: 13 live widgets ready",
            "status: NOMINAL",
        ],
    };

    grid.draw_box(0, 0, cols, rows, "round", Rgb::new(45, 165, 105), None);
    let scroll = (t * 0.9) as usize;
    let visible = rows.saturating_sub(4);
    for i in 0..visible {
        let line = lines[(i + scroll) % lines.len()];
        let col = if line.starts_with("[OK]") {
            Rgb::new(85, 255, 145)
        } else if line.starts_with('$') {
            Rgb::new(255, 215, 95)
        } else {
            Rgb::new(150, 225, 180)
        };
        grid.put_str(2, 2 + i, line, col);
    }
    grid.put_str(
        2,
        rows.saturating_sub(1),
        &format!(
            " CPU {:3.0}% | RAM {:3.0}% | DSK {:3.0}% ",
            live.system.cpu_pct, live.system.ram_pct, live.system.disk_pct
        ),
        Rgb::new(110, 245, 165),
    );
}

fn render_network(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(4, 8, 16));
    let cols = grid.cols;
    let rows = grid.rows;
    let mut nodes = [(0isize, 0isize); 12];
    for (i, slot) in nodes.iter_mut().enumerate() {
        let nx = (0.12 + hash2(i as i32, 1, seed) * 0.76) * cols as f32
            + (t * 0.8 + i as f32).sin() * 2.0;
        let ny = (0.14 + hash2(i as i32, 5, seed) * 0.72) * rows as f32
            + (t * 0.6 + i as f32).cos() * 1.5;
        *slot = (nx as isize, ny as isize);
    }
    if mouse.inside {
        nodes[0] = (
            (mouse.x * cols as f32) as isize,
            (mouse.y * rows as f32) as isize,
        );
    }
    for i in 0..nodes.len() {
        let j = (i + 1) % nodes.len();
        let k = (i + 3) % nodes.len();
        grid.draw_line(
            nodes[i].0,
            nodes[i].1,
            nodes[j].0,
            nodes[j].1,
            b'-',
            Rgb::new(40, 120, 180),
        );
        grid.draw_line(
            nodes[i].0,
            nodes[i].1,
            nodes[k].0,
            nodes[k].1,
            b'.',
            Rgb::new(35, 95, 150),
        );
    }
    for (i, &(nx, ny)) in nodes.iter().enumerate() {
        grid.set_i(
            nx,
            ny,
            if i == 0 { b'@' } else { b'O' },
            Rgb::new(110, 235, 255),
        );
    }
}

// ---------------------------------------------------------------------------
// Showcase, Drawings, Audio & Games
// ---------------------------------------------------------------------------

fn render_clock(grid: &mut CellGrid, _t: f32) {
    grid.clear(Rgb::new(6, 9, 16));
    let now = Local::now();
    let txt = format!("{:02}:{:02}:{:02}", now.hour(), now.minute(), now.second());
    let tw = big_text_width(&txt);
    if grid.cols >= tw + 2 && grid.rows >= BIG_TEXT_HEIGHT + 2 {
        let x = (grid.cols - tw) / 2;
        let y = (grid.rows - BIG_TEXT_HEIGHT) / 2;
        draw_big_text(grid, x, y, &txt, Rgb::new(160, 225, 255), b'#');
        grid.put_centered(
            y + BIG_TEXT_HEIGHT + 1,
            &now.format("%A, %d %B %Y").to_string(),
            Rgb::new(105, 165, 215),
        );
    } else {
        grid.put_centered(grid.rows / 2, &txt, Rgb::new(160, 225, 255));
    }
}

fn render_clockwork(grid: &mut CellGrid, t: f32) {
    grid.clear(Rgb::new(12, 9, 6));
    let gears = [
        (0.34, 0.45, 7.0, 1.0),
        (0.58, 0.56, 9.0, -0.78),
        (0.72, 0.36, 5.5, 1.3),
    ];
    let col = Rgb::new(225, 180, 95);
    for (gx, gy, gr, spd) in gears {
        let cx = gx * grid.cols as f32;
        let cy = gy * grid.rows as f32;
        for i in 0..24 {
            let a = i as f32 / 24.0 * TAU + t * spd;
            let r = if i % 2 == 0 { gr + 1.1 } else { gr };
            let px = (cx + a.cos() * r * 1.6) as isize;
            let py = (cy + a.sin() * r * 0.85) as isize;
            grid.set_i(px, py, if i % 2 == 0 { b'#' } else { b'o' }, col);
        }
        grid.set_i(cx as isize, cy as isize, b'+', Rgb::new(255, 230, 165));
    }
}

fn render_quotes(grid: &mut CellGrid, t: f32, _seed: u32) {
    grid.clear(Rgb::new(8, 10, 16));
    let quotes = [
        "Simplicity is the soul of efficiency.",
        "Pure Rust, zero browser bloat.",
        "Every pixel tells a story in monospace.",
        "Slow down and watch the characters drift.",
    ];
    let idx = ((t / 8.0) as usize) % quotes.len();
    grid.put_centered(grid.rows / 2, quotes[idx], Rgb::new(220, 230, 245));
    grid.put_centered(grid.rows / 2 + 2, "- HaemoASCII -", Rgb::new(105, 175, 225));
}

fn render_lettering(grid: &mut CellGrid, t: f32) {
    grid.clear(Rgb::new(6, 7, 14));
    let word = "HAEMO";
    let w = big_text_width(word);
    if grid.cols >= w + 2 && grid.rows >= BIG_TEXT_HEIGHT + 2 {
        let x = (grid.cols - w) / 2;
        let y = (grid.rows - BIG_TEXT_HEIGHT) / 2;
        let col = Rgb::new(95, 220, 255).lerp(Rgb::new(255, 110, 200), 0.5 + 0.5 * (t * 0.8).sin());
        draw_big_text(grid, x, y, word, col, b'#');
    } else {
        grid.put_centered(grid.rows / 2, word, Rgb::new(95, 220, 255));
    }
}

fn render_benchmark(grid: &mut CellGrid, t: f32, live: &LiveData) {
    grid.clear(Rgb::new(5, 10, 14));
    grid.draw_box(
        0,
        0,
        grid.cols,
        grid.rows,
        "double",
        Rgb::new(80, 215, 255),
        None,
    );
    grid.put_centered(1, "HaemoASCII Engine Telemetry", Rgb::new(180, 245, 255));
    grid.put_str(
        2,
        3,
        &format!(
            "Grid: {} x {} ({} cells)",
            grid.cols,
            grid.rows,
            grid.cols * grid.rows
        ),
        Rgb::new(145, 225, 195),
    );
    grid.put_str(
        2,
        4,
        &format!("Sim Time: {:.2}s", t),
        Rgb::new(145, 225, 195),
    );
    grid.put_str(
        2,
        5,
        &format!(
            "CPU: {:.1}%   RAM: {:.1}%   DISK: {:.1}%",
            live.system.cpu_pct, live.system.ram_pct, live.system.disk_pct
        ),
        Rgb::new(255, 215, 115),
    );
}

fn render_drawing(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(10, 11, 16));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    if id.contains("mandala") || id.contains("rose") {
        let petals = if id.contains("rose") { 5.0 } else { 8.0 };
        let rot = t * 0.35 + if mouse.inside { mouse.x * 2.0 } else { 0.0 };
        for i in 0..220 {
            let a = i as f32 / 220.0 * TAU;
            let r = (rows as f32 * 0.4) * (0.45 + 0.55 * (a * petals + rot).cos().abs());
            let px = (cx + a.cos() * r * 1.7) as isize;
            let py = (cy + a.sin() * r) as isize;
            let col = if id.contains("rose") {
                Rgb::new(255, 110, 145)
            } else {
                Rgb::new(125, 220, 255)
            };
            grid.set_i(px, py, b'*', col);
        }
    } else if id.contains("skyline") || id.contains("berge") {
        render_landscape(grid, id, t * 0.2, seed);
    } else {
        for i in 0..160 {
            let a = i as f32 / 160.0 * TAU;
            let r = (rows as f32 * 0.36) * (0.5 + 0.5 * (a * 3.0).sin());
            let px = (cx + a.cos() * r * 1.65) as isize;
            let py = (cy + a.sin() * r) as isize;
            grid.set_i(px, py, b'.', Rgb::new(235, 200, 145));
        }
    }
}

fn render_audio_viz(grid: &mut CellGrid, live: &LiveData, t: f32, _mouse: &MouseState) {
    grid.clear(Rgb::new(5, 6, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let bands = 48usize;
    let col_w = (cols / bands).max(1);
    for i in 0..bands.min(cols) {
        let level = if live.has_audio {
            live.audio_bands[i]
        } else {
            0.18 + 0.62 * (0.5 + 0.5 * (t * 3.6 + i as f32 * 0.32).sin())
        }
        .clamp(0.0, 1.0);
        let h = (level * rows.saturating_sub(2) as f32) as usize;
        for r in 0..h {
            let y = rows.saturating_sub(1 + r);
            let frac = r as f32 / rows.max(1) as f32;
            let c = Rgb::new(65, 215, 255).lerp(Rgb::new(255, 75, 185), frac);
            for dx in 0..col_w {
                grid.set(i * col_w + dx, y, if r + 1 == h { b'=' } else { b'#' }, c);
            }
        }
    }
}

fn render_game_blocks(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(6, 6, 16));
    let cols = grid.cols;
    let rows = grid.rows;
    grid.draw_box(0, 0, cols, rows, "round", Rgb::new(115, 160, 255), None);
    let palette = [
        Rgb::new(80, 225, 255),
        Rgb::new(255, 95, 195),
        Rgb::new(255, 215, 85),
        Rgb::new(95, 255, 145),
    ];
    for i in 0..8 {
        let fx = if i == 0 && mouse.inside {
            (mouse.x * cols as f32) as usize
        } else {
            2 + (hash2(i, 4, seed) * cols.saturating_sub(8) as f32) as usize
        };
        let fy = ((t * (4.0 + i as f32 * 0.6) + i as f32 * 5.0) as usize)
            % rows.saturating_sub(3).max(1)
            + 1;
        grid.fill_rect(fx, fy, 4, 2, b'#', palette[i as usize % palette.len()]);
    }
}

fn render_game_tower(grid: &mut CellGrid, t: f32, _seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(8, 6, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let stack = 8usize;
    let base_w = (cols / 3).max(8);
    let cx = cols / 2;
    for i in 0..stack {
        let w = base_w.saturating_sub(i);
        let y = rows.saturating_sub(2 + i * 2);
        let col = Rgb::new(255, 120, 85).lerp(Rgb::new(95, 225, 255), i as f32 / stack as f32);
        grid.fill_rect(cx.saturating_sub(w / 2), y, w.max(2), 1, b'#', col);
    }
    let swing = if mouse.inside {
        (mouse.x * cols.saturating_sub(8) as f32) as usize
    } else {
        (cx as f32 + (t * 2.4).sin() * (cols as f32 * 0.25)) as usize
    };
    grid.fill_rect(
        swing.saturating_sub(3),
        rows.saturating_sub(2 + stack * 2),
        7,
        1,
        b'=',
        Rgb::WHITE,
    );
}

fn render_game_maze(grid: &mut CellGrid, t: f32, seed: u32, _mouse: &MouseState) {
    grid.clear(Rgb::new(4, 9, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    for y in (0..rows).step_by(2) {
        for x in (0..cols).step_by(4) {
            if hash2(x as i32, y as i32, seed) > 0.45 {
                grid.put_str(x, y, "+---", Rgb::new(50, 120, 165));
            } else {
                grid.set(x, y, b'|', Rgb::new(50, 120, 165));
            }
        }
    }
    let px = ((t * 6.0) as usize) % cols.max(1);
    let py = ((t * 3.0) as usize) % rows.max(1);
    grid.set(px, py, b'@', Rgb::new(255, 235, 95));
}

fn render_game_starfighter(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(3, 5, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let ship_x = if mouse.inside {
        (mouse.x * cols as f32) as usize
    } else {
        ((cols as f32 * 0.5) + (t * 1.8).sin() * cols as f32 * 0.35) as usize
    };
    let ship_y = rows.saturating_sub(3);
    grid.put_str(
        ship_x.saturating_sub(1),
        ship_y,
        "/A\\",
        Rgb::new(115, 240, 255),
    );
    // Laser pulse
    let ly = ((ship_y as f32 - (t * 28.0) % rows.max(1) as f32).max(0.0)) as usize;
    grid.set(ship_x, ly, b'|', Rgb::new(255, 235, 95));
    // Asteroids
    for i in 0..16 {
        let ax = (hash2(i, 1, seed) * cols as f32) as usize;
        let ay = ((t * (4.0 + hash2(i, 2, seed) * 6.0) + i as f32 * 3.0) as usize) % rows.max(1);
        grid.set(ax, ay, b'O', Rgb::new(255, 120, 95));
    }
}

fn render_festive(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    if id == "silvester" {
        render_fireworks(grid, t, seed, mouse);
    } else {
        render_snow_cabin(grid, t, seed);
        grid.put_centered(
            2,
            if id == "weihnachtsdorf" {
                "* * *"
            } else {
                "(   )"
            },
            Rgb::new(255, 215, 100),
        );
    }
}

fn render_cozy(grid: &mut CellGrid, _id: &str, t: f32, _seed: u32) {
    grid.clear(Rgb::new(18, 11, 8));
    let cx = grid.cols / 2;
    let cy = grid.rows / 2;
    let steam = if (t * 2.5).sin() > 0.0 {
        "(  )"
    } else {
        " ) ("
    };
    grid.put_centered(cy.saturating_sub(3), steam, Rgb::new(225, 215, 200));
    grid.put_centered(cy.saturating_sub(1), " .------.", Rgb::new(240, 195, 130));
    grid.put_centered(cy, " |      |]", Rgb::new(240, 195, 130));
    grid.put_centered(cy + 1, " `------'", Rgb::new(240, 195, 130));
    let _ = cx;
}
