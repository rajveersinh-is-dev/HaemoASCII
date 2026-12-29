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
        let id = self.wallpaper_id.clone();

        if self.scene_kind != SceneKind::Tiles {
            self.last_tile_boxes.clear();
        }

        match self.scene_kind {
            SceneKind::Tiles => {
                self.last_tile_boxes = render_layout(grid, &self.layout, t, live, mouse);
            }
            SceneKind::Matrix => render_matrix(grid, &id, t, s, mouse),
            SceneKind::Starfield => render_starfield(grid, t, s, mouse),
            SceneKind::Galaxy => render_galaxy(grid, &id, t, s),
            SceneKind::BlackHole => render_black_hole(grid, &id, t, s, mouse),
            SceneKind::RingPlanet => render_ring_planet(grid, &id, t, s),
            SceneKind::Hyperspace => render_hyperspace(grid, t, s, mouse),
            SceneKind::Constellations => render_constellations(grid, t, s, mouse),
            SceneKind::Ocean => render_ocean(grid, &id, t, s),
            SceneKind::Waterfall => render_waterfall(grid, t, s),
            SceneKind::Aquarium | SceneKind::CoralReef => render_aquarium(grid, &id, t, s, mouse),
            SceneKind::Koi => render_koi(grid, &id, t, s, mouse),
            SceneKind::Jellyfish => render_jellyfish(grid, &id, t, s),
            SceneKind::Underwater => render_underwater(grid, t, s),
            SceneKind::Landscape => render_landscape(grid, &id, t, s),
            SceneKind::Sakura => render_sakura(grid, &id, t, s, mouse),
            SceneKind::Aurora => render_aurora(grid, t, s),
            SceneKind::Desert => render_desert(grid, &id, t, s),
            SceneKind::Volcano => render_volcano(grid, &id, t, s),
            SceneKind::SnowCabin => render_snow_cabin(grid, t, s),
            SceneKind::Clouds => render_clouds(grid, &id, t, s, mouse),
            SceneKind::TimeOfDay => render_time_of_day(grid, t, s),
            SceneKind::LiveWeather => render_live_weather(grid, live, t, s),
            SceneKind::Seasons => render_seasons(grid, t, s),
            SceneKind::Fire => render_fire(grid, &id, t, s, mouse),
            SceneKind::Fireworks => render_fireworks(grid, t, s, mouse),
            SceneKind::Thunderstorm => render_thunderstorm(grid, t, s),
            SceneKind::Phoenix => render_phoenix(grid, t, s),
            SceneKind::Dragon => render_dragon(grid, &id, t, s),
            SceneKind::Plasma => render_plasma(grid, t, s, mouse),
            SceneKind::LavaLamp => render_lava_lamp(grid, t, s, mouse),
            SceneKind::Kaleidoscope => render_kaleidoscope(grid, t, s, mouse),
            SceneKind::LiquidMetal => render_liquid_metal(grid, t, s, mouse),
            SceneKind::MagneticField => render_magnetic_field(grid, t, s, mouse),
            SceneKind::Torus => render_torus(grid, t, mouse),
            SceneKind::Gravity => render_gravity(grid, t, s, mouse),
            SceneKind::Ink => render_ink(grid, t, s, mouse),
            SceneKind::Life => self.render_life(grid, mouse),
            SceneKind::Swarm => render_swarm(grid, &id, t, s, mouse),
            SceneKind::Creature => render_creature(grid, &id, t, s, mouse),
            SceneKind::Synthwave => render_synthwave(grid, t, s),
            SceneKind::Cyberpunk | SceneKind::NeonCity => render_cyberpunk(grid, &id, t, s, mouse),
            SceneKind::Train => render_train(grid, &id, t, s),
            SceneKind::Lighthouse => render_lighthouse(grid, &id, t, s),
            SceneKind::RainWindow => render_rain_window(grid, &id, t, s, mouse),
            SceneKind::Terminal
            | SceneKind::CodeEditor
            | SceneKind::Boot
            | SceneKind::Processes => {
                render_terminal_family(grid, self.scene_kind, &id, t, s, live)
            }
            SceneKind::Network => render_network(grid, t, s, mouse),
            SceneKind::Clock => render_clock(grid, t),
            SceneKind::Clockwork => render_clockwork(grid, t),
            SceneKind::Quotes => render_quotes(grid, t, s),
            SceneKind::Lettering => render_lettering(grid, t),
            SceneKind::Benchmark => render_benchmark(grid, t, live),
            SceneKind::Drawing => render_drawing(grid, &id, t, s, mouse),
            SceneKind::AudioViz => render_audio_viz(grid, live, t, mouse),
            SceneKind::GameSnake => self.render_game_snake(grid, mouse),
            SceneKind::GameBlocks => render_game_blocks(grid, t, s, mouse),
            SceneKind::GameTower => render_game_tower(grid, t, s, mouse),
            SceneKind::GameMaze => render_game_maze(grid, t, s, mouse),
            SceneKind::GameStarfighter => render_game_starfighter(grid, t, s, mouse),
            SceneKind::Festive => render_festive(grid, &id, t, s, mouse),
            SceneKind::CozyScene => render_cozy(grid, &id, t, s),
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
// Matrix & Space Families
// ---------------------------------------------------------------------------

fn render_matrix(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let is_neon = id == "neonfall";
    grid.clear(if is_neon {
        Rgb::new(5, 3, 14)
    } else {
        Rgb::new(2, 9, 4)
    });
    let glyphs = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ@#$%&*+-=";
    let cols = grid.cols;
    let rows = grid.rows;
    let mx = mouse.x * cols as f32;
    let my = mouse.y * rows as f32;

    for x in 0..cols {
        let h = hash2(x as i32, 17, seed);
        if h < 0.14 {
            continue;
        }
        let speed = 6.0 + h * 15.0;
        let len = 6 + (h * (rows as f32 * 0.55).max(8.0)) as usize;
        let head = ((t * speed + h * rows as f32 * 5.0) as usize) % (rows + len + 4);
        let col_base = if is_neon {
            let hue = ((x as f32 * 0.08 + t * 0.25).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
            Rgb::new(0, 230, 255).lerp(Rgb::new(255, 65, 200), hue)
        } else {
            Rgb::new(28, 225, 86)
        };

        for k in 0..len {
            if head >= k {
                let y = head - k;
                if y < rows {
                    let fade = 1.0 - k as f32 / len as f32;
                    let idx =
                        ((x * 7 + y * 13 + (t * 9.0 + h * 30.0) as usize) % glyphs.len()) as usize;
                    let mut c = if k == 0 {
                        col_base.lerp(Rgb::WHITE, 0.85)
                    } else {
                        col_base.shade(0.18 + 0.82 * fade * fade)
                    };
                    if mouse.inside {
                        let d2 = (x as f32 - mx).powi(2) + (y as f32 - my).powi(2);
                        if d2 < 36.0 {
                            c = c.lerp(Rgb::WHITE, (1.0 - d2 / 36.0) * 0.7);
                        }
                    }
                    grid.set(x, y, glyphs[idx], c);
                }
            }
        }
    }
}

fn render_starfield(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(3, 5, 12));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5
        + if mouse.inside {
            (mouse.x - 0.5) * 8.0
        } else {
            0.0
        };
    let cy = rows as f32 * 0.5
        + if mouse.inside {
            (mouse.y - 0.5) * 5.0
        } else {
            0.0
        };
    for i in 0..180 {
        let a = hash2(i, 1, seed) * TAU;
        let speed = 0.25 + hash2(i, 2, seed) * 0.9;
        let z = ((hash2(i, 3, seed) + t * speed * 0.28) % 1.0).max(0.05);
        let r = (1.0 - z) * 0.85;
        let x = (cx + a.cos() * r * cols as f32 * 0.65).round() as isize;
        let y = (cy + a.sin() * r * rows as f32 * 0.65).round() as isize;
        let bright = (1.0 - z).clamp(0.1, 1.0);
        let ch = if bright > 0.8 {
            b'*'
        } else if bright > 0.5 {
            b'+'
        } else {
            b'.'
        };
        let col = Rgb::new(140, 185, 255).lerp(Rgb::WHITE, bright);
        grid.set_i(x, y, ch, col.shade(bright));
    }
}

fn render_galaxy(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let neon = id.contains("neon");
    grid.clear(Rgb::new(3, 2, 10));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let ramp = b" .,:;+*#%@";
    let pal = if neon {
        [
            Rgb::new(30, 10, 80),
            Rgb::new(255, 65, 210),
            Rgb::new(70, 245, 255),
            Rgb::WHITE,
        ]
    } else {
        [
            Rgb::new(20, 30, 85),
            Rgb::new(120, 110, 255),
            Rgb::new(255, 210, 150),
            Rgb::WHITE,
        ]
    };

    for y in 0..rows {
        for x in 0..cols {
            let dx = (x as f32 - cx) / (cols as f32 * 0.45).max(1.0);
            let dy = (y as f32 - cy) / (rows as f32 * 0.45).max(1.0) * 1.15;
            let r = (dx * dx + dy * dy).sqrt();
            if r > 1.35 {
                if hash2(x as i32, y as i32, seed) > 0.992 {
                    grid.set(x, y, b'.', Rgb::new(150, 170, 210).shade(0.6));
                }
                continue;
            }
            let theta = dy.atan2(dx) - r * 3.8 + t * 0.45;
            let arms = (theta * 2.0).cos().powi(2);
            let core = (-r * r * 5.2).exp();
            let noise = hash2(x as i32, y as i32, seed.wrapping_add(11)) * 0.25;
            let v =
                (arms * (1.0 - r * 0.7).max(0.0) * 0.85 + core + noise * (1.0 - r * 0.6).max(0.0))
                    .clamp(0.0, 1.0);
            if v > 0.22 {
                let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], gradient(&pal, v));
            }
        }
    }
}

fn render_black_hole(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let eclipse = id == "sonnenfinsternis";
    grid.clear(Rgb::new(2, 2, 6));
    let cols = grid.cols;
    let rows = grid.rows;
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
        Rgb::new(70, 15, 5),
        Rgb::new(255, 110, 25),
        Rgb::new(255, 220, 120),
        Rgb::WHITE,
    ];

    for y in 0..rows {
        for x in 0..cols {
            let dx = (x as f32 - cx) / (rows as f32 * 0.55).max(1.0);
            let dy = (y as f32 - cy) / (rows as f32 * 0.36).max(1.0);
            let r = (dx * dx + dy * dy).sqrt();
            if r < 0.42 {
                continue; // Event horizon / lunar disk
            }
            let ring = (-(r - 0.52).abs() * 9.0).exp();
            let disk = if !eclipse {
                let dr = (dx * dx + (dy * 3.1).powi(2)).sqrt();
                if dr > 0.45 && dr < 2.2 {
                    let ang = (dy * 3.1).atan2(dx) + t * (1.8 / dr.max(0.5));
                    (0.5 + 0.5 * (ang * 3.0).sin()) * (1.0 - dr / 2.2)
                } else {
                    0.0
                }
            } else {
                let flare =
                    (-(r - 0.5).abs() * 4.2).exp() * (0.65 + 0.35 * (dy.atan2(dx) * 8.0 + t).sin());
                flare
            };
            let v = (ring * 0.95 + disk * 0.8).clamp(0.0, 1.0);
            if v > 0.14 {
                let idx = ((v * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], gradient(&pal, v));
            } else if hash2(x as i32, y as i32, seed) > 0.993 {
                grid.set(x, y, b'.', Rgb::new(170, 185, 220).shade(0.6));
            }
        }
    }
}

fn render_ring_planet(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let blue = id == "blauer-planet";
    grid.clear(Rgb::new(3, 5, 13));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let pr = (rows as f32 * 0.33).max(4.0);
    let ramp = b" .:-=+*#%@";

    for y in 0..rows {
        for x in 0..cols {
            let dx = (x as f32 - cx) * 0.52;
            let dy = y as f32 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            if r <= pr {
                let nx = dx / pr;
                let ny = dy / pr;
                let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                let light = (nx * 0.55 - ny * 0.3 + nz * 0.72).clamp(0.08, 1.0);
                let band = fbm2(nx * 2.2 + t * 0.14, ny * 3.0, 2, seed);
                let col = if blue {
                    if band > 0.54 {
                        Rgb::new(60, 175, 105)
                    } else {
                        Rgb::new(38, 118, 225)
                    }
                    .shade(light * 1.15)
                } else {
                    let pal = [
                        Rgb::new(150, 95, 60),
                        Rgb::new(225, 175, 115),
                        Rgb::new(248, 222, 180),
                    ];
                    gradient(&pal, band).shade(light * 1.15)
                };
                let idx = ((light * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], col);
            } else if !blue {
                let rx = dx;
                let ry = dy * 3.2;
                let rr = (rx * rx + ry * ry).sqrt();
                if rr > pr * 1.25 && rr < pr * 2.1 && (dy < 0.0 || r > pr) {
                    let ring_wave = (0.5 + 0.5 * ((rr - pr) * 1.4).sin()).clamp(0.2, 1.0);
                    let ch = if ring_wave > 0.7 { b'=' } else { b'-' };
                    grid.set(x, y, ch, Rgb::new(220, 195, 155).shade(ring_wave));
                } else if hash2(x as i32, y as i32, seed) > 0.99 {
                    grid.set(x, y, b'.', Rgb::new(180, 200, 230).shade(0.65));
                }
            } else if hash2(x as i32, y as i32, seed) > 0.988 {
                grid.set(x, y, b'.', Rgb::new(170, 210, 255).shade(0.65));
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
    for i in 0..140 {
        let a = hash2(i, 5, seed) * TAU;
        let p = ((hash2(i, 9, seed) + t * 0.85) % 1.0).max(0.05);
        let r0 = p * p * 0.95;
        let r1 = (p + 0.14).powi(2) * 0.95;
        let x0 = (cx + a.cos() * r0 * cols as f32 * 0.65) as isize;
        let y0 = (cy + a.sin() * r0 * rows as f32 * 0.65) as isize;
        let x1 = (cx + a.cos() * r1 * cols as f32 * 0.65) as isize;
        let y1 = (cy + a.sin() * r1 * rows as f32 * 0.65) as isize;
        let col = Rgb::new(90, 175, 255).lerp(Rgb::WHITE, p);
        let ch = if p > 0.65 {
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
    grid.clear(Rgb::new(4, 7, 18));
    let cols = grid.cols;
    let rows = grid.rows;
    let mut stars: Vec<(isize, isize)> = Vec::with_capacity(18);
    for i in 0..18 {
        let sx = (hash2(i, 3, seed) * (cols.saturating_sub(6) as f32) + 3.0) as isize;
        let sy = (hash2(i, 7, seed) * (rows.saturating_sub(4) as f32) + 2.0) as isize;
        stars.push((sx, sy));
    }
    for i in 0..stars.len() {
        for j in (i + 1)..stars.len() {
            let dx = stars[i].0 - stars[j].0;
            let dy = stars[i].1 - stars[j].1;
            let d2 = dx * dx + dy * dy * 3;
            if d2 < 260 && (i + j) % 2 == 0 {
                grid.draw_line(
                    stars[i].0,
                    stars[i].1,
                    stars[j].0,
                    stars[j].1,
                    b'.',
                    Rgb::new(60, 100, 165),
                );
            }
        }
    }
    for (idx, &(sx, sy)) in stars.iter().enumerate() {
        let tw = 0.65 + 0.35 * (t * 2.2 + idx as f32).sin();
        let ch = if tw > 0.85 { b'*' } else { b'+' };
        grid.set_i(sx, sy, ch, Rgb::new(220, 235, 255).shade(tw));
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
        Rgb::new(4, 8, 22)
    } else {
        Rgb::new(6, 16, 36)
    });
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = rows * 2 / 5;

    for y in 0..horizon {
        for x in 0..cols {
            if hash2(x as i32, y as i32, seed) > 0.985 {
                grid.set(x, y, b'.', Rgb::new(190, 215, 255).shade(0.7));
            }
        }
    }
    // Moon / glow
    let mx = cols * 3 / 4;
    let my = horizon / 2;
    grid.put_str(mx.saturating_sub(1), my, "(O)", Rgb::new(245, 235, 195));

    for y in horizon..rows {
        let depth = (y - horizon) as f32 / (rows - horizon).max(1) as f32;
        for x in 0..cols {
            let fx = x as f32;
            let wave = (fx * 0.16 + t * (1.6 + depth)).sin()
                + 0.5 * (fx * 0.08 - t * 1.1 + y as f32 * 0.4).cos();
            let ch = if wave > 0.95 {
                b'~'
            } else if wave > 0.25 {
                b'-'
            } else if wave > -0.4 {
                b'='
            } else {
                b'.'
            };
            let col = if neon {
                Rgb::new(15, 95, 195).lerp(Rgb::new(80, 245, 255), depth * 0.5 + 0.2)
            } else {
                Rgb::new(18, 82, 148)
                    .lerp(Rgb::new(120, 210, 245), (wave * 0.4 + 0.4).clamp(0.0, 1.0))
            };
            grid.set(x, y, ch, col);
        }
    }

    if id == "piratenschiff" && cols > 24 && rows > 12 {
        let sx = ((cols as f32 * 0.5) + (t * 0.8).sin() * 6.0) as isize;
        let sy = horizon as isize + (t * 2.0).sin().round() as isize;
        let ship = ["    |\\    ", "    | \\   ", "  __|__\\_ ", "  \\_____/ "];
        for (ry, line) in ship.iter().enumerate() {
            for (rx, ch) in line.bytes().enumerate() {
                if ch != b' ' {
                    grid.set_i(
                        sx - 5 + rx as isize,
                        sy - 3 + ry as isize,
                        ch,
                        Rgb::new(220, 185, 145),
                    );
                }
            }
        }
    }
}

fn render_waterfall(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(4, 14, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    let left = cols / 3;
    let right = cols * 2 / 3;
    for y in 0..rows {
        for x in 0..cols {
            if x >= left && x <= right {
                let flow = hash2(x as i32, (y as f32 - t * 14.0) as i32, seed);
                let ch = if y + 2 >= rows {
                    b'~'
                } else if flow > 0.72 {
                    b'|'
                } else if flow > 0.42 {
                    b':'
                } else {
                    b'!'
                };
                let col = Rgb::new(65, 175, 235).lerp(Rgb::WHITE, (flow * 0.75).clamp(0.0, 1.0));
                grid.set(x, y, ch, col);
            } else {
                let cliff = hash2(x as i32, y as i32, seed.wrapping_add(7));
                if cliff > 0.45 {
                    grid.set(
                        x,
                        y,
                        if cliff > 0.8 { b'#' } else { b':' },
                        Rgb::new(48, 74, 72),
                    );
                }
            }
        }
    }
}

fn render_aquarium(grid: &mut CellGrid, id: &str, t: f32, seed: u32, mouse: &MouseState) {
    let reef = id == "korallenriff";
    grid.clear(if reef {
        Rgb::new(4, 18, 30)
    } else {
        Rgb::new(4, 14, 26)
    });
    let cols = grid.cols;
    let rows = grid.rows;

    // Rising bubbles
    for i in 0..24 {
        let bx = (hash2(i, 2, seed) * cols as f32) as usize;
        let by = rows.saturating_sub(1).saturating_sub(
            ((t * (3.0 + hash2(i, 4, seed) * 4.0) + i as f32 * 3.0) as usize) % rows.max(1),
        );
        grid.set(
            bx,
            by,
            if i % 3 == 0 { b'O' } else { b'o' },
            Rgb::new(145, 225, 255),
        );
    }
    // Seaweed / coral
    for x in (2..cols).step_by(5) {
        let h = 2 + (hash2(x as i32, 9, seed) * 6.0) as usize;
        for k in 0..h {
            let sway = ((t * 2.0 + x as f32 * 0.3 + k as f32 * 0.5).sin()).round() as isize;
            let col = if reef && x % 10 == 2 {
                Rgb::new(255, 110, 145)
            } else {
                Rgb::new(45, 175, 105)
            };
            grid.set_i(
                x as isize + sway,
                (rows.saturating_sub(1 + k)) as isize,
                b'(',
                col,
            );
        }
    }
    // Fish
    let fish_colors = [
        Rgb::new(255, 165, 55),
        Rgb::new(255, 95, 130),
        Rgb::new(95, 225, 255),
        Rgb::new(255, 230, 85),
    ];
    for i in 0..8 {
        let speed = 4.0 + hash2(i, 8, seed) * 6.0;
        let dir_right = i % 2 == 0;
        let raw_x = ((t * speed + i as f32 * 13.0) as usize) % (cols + 10);
        let fx = if dir_right {
            raw_x as isize - 5
        } else {
            cols as isize + 4 - raw_x as isize
        };
        let mut fy = ((0.18 + hash2(i, 12, seed) * 0.62) * rows as f32) as isize;
        if mouse.inside {
            let target_y = (mouse.y * rows as f32) as isize;
            fy += ((target_y - fy) / 6).clamp(-2, 2);
        }
        let sprite = if dir_right { "><>" } else { "<><" };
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
        Rgb::new(6, 22, 26)
    });
    let cols = grid.cols;
    let rows = grid.rows;
    // Water ripples
    if mouse.inside {
        let mx = mouse.x * cols as f32;
        let my = mouse.y * rows as f32;
        for y in 0..rows {
            for x in 0..cols {
                let d = ((x as f32 - mx).powi(2) + (y as f32 - my).powi(2) * 3.0).sqrt();
                let ring = ((d - t * 9.0) * 0.8).sin();
                if d < 18.0 && ring > 0.72 {
                    grid.set(x, y, b'~', Rgb::new(110, 210, 230).shade(1.0 - d / 18.0));
                }
            }
        }
    }
    for i in 0..5 {
        let phase = t * (0.45 + i as f32 * 0.08) + hash2(i, 1, seed) * TAU;
        let cx = cols as f32 * 0.5 + (phase).cos() * cols as f32 * 0.34;
        let cy = rows as f32 * 0.5 + (phase * 1.4).sin() * rows as f32 * 0.3;
        let col = if neon {
            if i % 2 == 0 {
                Rgb::new(255, 85, 195)
            } else {
                Rgb::new(65, 240, 255)
            }
        } else if i % 2 == 0 {
            Rgb::new(255, 120, 45)
        } else {
            Rgb::new(250, 245, 230)
        };
        for seg in 0..6 {
            let sp = phase - seg as f32 * 0.14;
            let sx = (cols as f32 * 0.5 + sp.cos() * cols as f32 * 0.34) as isize;
            let sy = (rows as f32 * 0.5 + (sp * 1.4).sin() * rows as f32 * 0.3) as isize;
            let ch = if seg == 0 {
                b'O'
            } else if seg < 4 {
                b'o'
            } else {
                b'~'
            };
            grid.set_i(sx, sy, ch, col.shade(1.0 - seg as f32 * 0.1));
        }
        let _ = (cx, cy);
    }
}

fn render_jellyfish(grid: &mut CellGrid, id: &str, t: f32, seed: u32) {
    let neon = id == "neonqualle";
    grid.clear(Rgb::new(4, 5, 18));
    let cols = grid.cols;
    let rows = grid.rows;
    for i in 0..4 {
        let jx = (hash2(i, 3, seed) * 0.72 + 0.14) * cols as f32 + (t * 0.7 + i as f32).sin() * 4.0;
        let jy = ((hash2(i, 7, seed) - t * 0.08).rem_euclid(1.0)) * rows as f32;
        let col = if neon {
            if i % 2 == 0 {
                Rgb::new(255, 95, 235)
            } else {
                Rgb::new(80, 235, 255)
            }
        } else {
            Rgb::new(155, 175, 255)
        };
        grid.put_str(jx.max(0.0) as usize, jy.max(0.0) as usize, "(===)", col);
        for k in 1..6 {
            let sway = ((t * 3.0 + k as f32 * 0.7 + i as f32).sin()).round() as isize;
            grid.set_i(
                jx as isize + 1 + sway,
                jy as isize + k,
                b'~',
                col.shade(0.75 - k as f32 * 0.1),
            );
            grid.set_i(
                jx as isize + 3 + sway,
                jy as isize + k,
                b':',
                col.shade(0.75 - k as f32 * 0.1),
            );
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
    let sky = if id == "herbstwald" {
        Rgb::new(28, 16, 10)
    } else if id == "eisberge" {
        Rgb::new(10, 22, 42)
    } else {
        Rgb::new(8, 14, 28)
    };
    grid.clear(sky);
    let cols = grid.cols;
    let rows = grid.rows;
    let ridge_y = rows as f32 * 0.48;
    let mtn_col = if id == "eisberge" {
        Rgb::new(135, 205, 245)
    } else if id == "herbstwald" {
        Rgb::new(215, 115, 45)
    } else if id == "bambus" || id == "dschungel" {
        Rgb::new(55, 175, 95)
    } else {
        Rgb::new(105, 145, 195)
    };

    for x in 0..cols {
        let h = fbm2(x as f32 * 0.08, 1.5, 3, seed) * rows as f32 * 0.35;
        let top = (ridge_y - h).max(1.0) as usize;
        for y in top..rows {
            let depth = (y - top) as f32 / (rows - top).max(1) as f32;
            let ch = if y == top {
                b'^'
            } else if depth < 0.25 {
                b'/'
            } else if depth < 0.6 {
                b'#'
            } else {
                b':'
            };
            grid.set(x, y, ch, mtn_col.shade(1.0 - depth * 0.55));
        }
    }
    // Falling leaves / mist
    for i in 0..26 {
        let lx =
            ((hash2(i, 2, seed) * cols as f32 + t * 2.5).rem_euclid(cols.max(1) as f32)) as usize;
        let ly = ((hash2(i, 6, seed) * rows as f32 + t * (1.5 + hash2(i, 8, seed) * 2.0))
            .rem_euclid(rows.max(1) as f32)) as usize;
        grid.set(
            lx,
            ly,
            if id == "herbstwald" { b'*' } else { b'.' },
            mtn_col.lerp(Rgb::WHITE, 0.4),
        );
    }
}

fn render_sakura(grid: &mut CellGrid, _id: &str, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(18, 10, 22));
    let cols = grid.cols;
    let rows = grid.rows;
    // Trunk
    let tx = cols / 4;
    for y in (rows / 3)..rows {
        grid.set(tx, y, b'|', Rgb::new(108, 72, 62));
        grid.set(tx + 1, y, b'|', Rgb::new(92, 60, 52));
    }
    // Blossom canopy
    for y in 1..(rows / 2 + 2) {
        for x in 0..(cols * 2 / 3) {
            let d = ((x as f32 - tx as f32) / (cols as f32 * 0.28)).powi(2)
                + ((y as f32 - rows as f32 * 0.28) / (rows as f32 * 0.22)).powi(2);
            if d < 1.0 && hash2(x as i32, y as i32, seed) > 0.35 {
                let c = Rgb::new(255, 145, 195)
                    .lerp(Rgb::new(255, 220, 235), hash2(x as i32, y as i32, seed + 5));
                grid.set(x, y, if d < 0.4 { b'@' } else { b'*' }, c);
            }
        }
    }
    // Drifting petals
    let wind = if mouse.inside {
        (mouse.x - 0.5) * 14.0
    } else {
        4.5
    };
    for i in 0..48 {
        let px =
            ((hash2(i, 1, seed) * cols as f32 + t * wind).rem_euclid(cols.max(1) as f32)) as usize;
        let py = ((hash2(i, 4, seed) * rows as f32 + t * (2.2 + hash2(i, 9, seed) * 2.4))
            .rem_euclid(rows.max(1) as f32)) as usize;
        grid.set(
            px,
            py,
            if i % 2 == 0 { b'.' } else { b'*' },
            Rgb::new(255, 175, 212),
        );
    }
}

fn render_aurora(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(4, 9, 18));
    let cols = grid.cols;
    let rows = grid.rows;
    let pal = [
        Rgb::new(20, 215, 145),
        Rgb::new(60, 175, 255),
        Rgb::new(175, 95, 255),
    ];
    for y in 0..(rows * 3 / 4) {
        let fy = y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let fx = x as f32 / cols.max(1) as f32;
            let wave = (fx * 7.0 + t * 0.7).sin() * 0.14 + (fx * 13.0 - t * 0.45).cos() * 0.06;
            let band = (-((fy - (0.32 + wave)) * 6.5).powi(2)).exp();
            if band > 0.18 {
                let ch = if band > 0.72 {
                    b'#'
                } else if band > 0.45 {
                    b':'
                } else {
                    b'.'
                };
                grid.set(
                    x,
                    y,
                    ch,
                    gradient(&pal, (fx + t * 0.08).fract()).shade(band),
                );
            } else if hash2(x as i32, y as i32, seed) > 0.992 {
                grid.set(x, y, b'.', Rgb::new(210, 225, 255).shade(0.75));
            }
        }
    }
    // Snowy horizon
    for y in (rows * 3 / 4)..rows {
        for x in 0..cols {
            grid.set(x, y, b'_', Rgb::new(125, 155, 190).shade(0.45));
        }
    }
}

fn render_desert(grid: &mut CellGrid, _id: &str, t: f32, seed: u32) {
    grid.clear(Rgb::new(26, 12, 8));
    let cols = grid.cols;
    let rows = grid.rows;
    let pal = [
        Rgb::new(135, 62, 24),
        Rgb::new(225, 138, 62),
        Rgb::new(255, 205, 125),
    ];
    for layer in 0..3 {
        let base_y = rows as f32 * (0.48 + layer as f32 * 0.16);
        let col = pal[layer];
        for x in 0..cols {
            let dune = ((x as f32 * 0.09 + t * 0.12 * (layer + 1) as f32 + layer as f32 * 2.0)
                .sin())
                * 3.5;
            let y0 = (base_y + dune) as usize;
            for y in y0..rows {
                grid.set(
                    x,
                    y,
                    if y == y0 { b'-' } else { b':' },
                    col.shade(0.9 - (y - y0) as f32 * 0.03),
                );
            }
        }
    }
    // Stars
    for y in 0..(rows / 3) {
        for x in 0..cols {
            if hash2(x as i32, y as i32, seed) > 0.985 {
                grid.set(x, y, b'.', Rgb::new(255, 228, 195).shade(0.75));
            }
        }
    }
}

fn render_volcano(grid: &mut CellGrid, _id: &str, t: f32, seed: u32) {
    grid.clear(Rgb::new(14, 6, 6));
    let cols = grid.cols;
    let rows = grid.rows;
    let cx = cols / 2;
    for y in (rows / 2)..rows {
        let spread = ((y - rows / 2) as f32 * 1.45) as usize + 3;
        for x in cx.saturating_sub(spread)..=(cx + spread).min(cols.saturating_sub(1)) {
            let edge = x == cx.saturating_sub(spread) || x == cx + spread;
            grid.set(x, y, if edge { b'/' } else { b'#' }, Rgb::new(62, 42, 40));
        }
    }
    // Rising embers & lava plume
    for i in 0..70 {
        let p = (hash2(i, 3, seed) + t * (0.45 + hash2(i, 5, seed) * 0.4)).fract();
        let ex = cx as isize + ((hash2(i, 9, seed) - 0.5) * (6.0 + p * 26.0)) as isize;
        let ey = (rows as f32 * 0.52 - p * rows as f32 * 0.5) as isize;
        let c = Rgb::new(255, 235, 130).lerp(Rgb::new(225, 45, 18), p);
        grid.set_i(ex, ey, if p < 0.35 { b'@' } else { b'*' }, c);
    }
}

fn render_snow_cabin(grid: &mut CellGrid, t: f32, seed: u32) {
    grid.clear(Rgb::new(6, 12, 24));
    let cols = grid.cols;
    let rows = grid.rows;
    let ground = rows * 3 / 4;
    for y in ground..rows {
        for x in 0..cols {
            grid.set(
                x,
                y,
                if y == ground { b'_' } else { b'.' },
                Rgb::new(210, 228, 250).shade(0.75),
            );
        }
    }
    let cx = cols / 2;
    let cabin = [
        "    /\\    ",
        "   /  \\   ",
        "  /____\\  ",
        "  | [] |  ",
        "  |____|  ",
    ];
    for (ry, line) in cabin.iter().enumerate() {
        grid.put_str(
            cx.saturating_sub(5),
            ground.saturating_sub(5) + ry,
            line,
            Rgb::new(235, 195, 130),
        );
    }
    for i in 0..55 {
        let sx = ((hash2(i, 2, seed) * cols as f32 + (t + i as f32).sin() * 2.0)
            .rem_euclid(cols.max(1) as f32)) as usize;
        let sy =
            ((hash2(i, 8, seed) * rows as f32 + t * 3.0).rem_euclid(rows.max(1) as f32)) as usize;
        grid.set(sx, sy, b'*', Rgb::new(230, 242, 255));
    }
}

fn render_clouds(grid: &mut CellGrid, _id: &str, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(14, 28, 56));
    let cols = grid.cols;
    let rows = grid.rows;
    let ramp = b" .:-=+*#";
    let shift = if mouse.inside { mouse.x * 2.0 } else { 0.0 };
    for y in 0..rows {
        for x in 0..cols {
            let n = fbm2(x as f32 * 0.07 + t * 0.25 + shift, y as f32 * 0.14, 3, seed);
            if n > 0.50 {
                let f = ((n - 0.50) * 2.5).clamp(0.0, 1.0);
                let idx = ((f * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], Rgb::new(145, 185, 235).lerp(Rgb::WHITE, f));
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
    grid.clear(Rgb::new(10, 4, 2));
    let cols = grid.cols;
    let rows = grid.rows;
    let ramp = b" .:-=+*#%@";
    let pal = [
        Rgb::new(110, 14, 4),
        Rgb::new(255, 85, 16),
        Rgb::new(255, 195, 55),
        Rgb::WHITE,
    ];
    let cx = if candle {
        cols as f32 * 0.5
    } else {
        cols as f32 * 0.5
    };
    let half_w = if candle {
        5.0
    } else {
        (cols as f32 * 0.28).max(8.0)
    };
    let wind = if mouse.inside {
        (mouse.x - 0.5) * 4.0
    } else {
        0.0
    };

    for y in 0..rows {
        let fy = 1.0 - y as f32 / rows.max(1) as f32;
        for x in 0..cols {
            let dx = (x as f32 - (cx + wind * fy)).abs() / half_w;
            if dx > 1.2 {
                continue;
            }
            let n = fbm2(x as f32 * 0.2, y as f32 * 0.25 + t * 5.0, 2, seed);
            let intensity =
                ((1.0 - fy * 1.15) * (1.0 - dx * 0.85) + (n - 0.45) * 0.8).clamp(0.0, 1.0);
            if intensity > 0.2 {
                let idx = ((intensity * (ramp.len() - 1) as f32) as usize).min(ramp.len() - 1);
                grid.set(x, y, ramp[idx], gradient(&pal, intensity));
            }
        }
    }
}

fn render_fireworks(grid: &mut CellGrid, t: f32, seed: u32, mouse: &MouseState) {
    grid.clear(Rgb::new(4, 5, 14));
    let cols = grid.cols;
    let rows = grid.rows;
    let colors = [
        Rgb::new(255, 105, 145),
        Rgb::new(110, 235, 255),
        Rgb::new(255, 220, 85),
        Rgb::new(175, 125, 255),
    ];
    for b in 0..4 {
        let phase = (t * 0.65 + b as f32 * 0.25).fract();
        let bx = if b == 0 && mouse.inside {
            mouse.x * cols as f32
        } else {
            (0.18 + hash2(b, (t * 0.65 + b as f32 * 0.25) as i32, seed) * 0.64) * cols as f32
        };
        let by =
            (0.2 + hash2(b + 5, (t * 0.65 + b as f32 * 0.25) as i32, seed) * 0.35) * rows as f32;
        let col = colors[b as usize % colors.len()];
        for s in 0..24 {
            let a = s as f32 / 24.0 * TAU;
            let r = phase * (rows as f32 * 0.42);
            let px = (bx + a.cos() * r * 1.55) as isize;
            let py = (by + a.sin() * r * 0.9 + phase * phase * 4.0) as isize;
            let ch = if phase < 0.3 {
                b'@'
            } else if phase < 0.7 {
                b'*'
            } else {
                b'.'
            };
            grid.set_i(px, py, ch, col.shade(1.0 - phase * 0.85));
        }
    }
}

fn render_thunderstorm(grid: &mut CellGrid, t: f32, seed: u32) {
    let flash = ((t * 3.1).sin() * (t * 7.3).cos())
        .powf(8.0)
        .clamp(0.0, 1.0);
    grid.clear(Rgb::new(5, 8, 18).lerp(Rgb::new(55, 70, 95), flash * 0.7));
    render_rain_window(grid, "regennacht", t, seed, &MouseState::default());
    if flash > 0.25 {
        let mut bx = (hash2((t * 2.0) as i32, 1, seed) * grid.cols as f32 * 0.7
            + grid.cols as f32 * 0.15) as isize;
        let mut by = 0isize;
        for step in 0..grid.rows {
            let nx = bx + ((hash2(step as i32, (t * 4.0) as i32, seed) - 0.5) * 4.0) as isize;
            let ny = by + 1;
            grid.draw_line(bx, by, nx, ny, b'/', Rgb::new(225, 240, 255));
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

/// Classic shaded rotating 3D ASCII donut (`torus`).
fn render_torus(grid: &mut CellGrid, t: f32, mouse: &MouseState) {
    grid.clear(Rgb::new(4, 6, 12));
    let cols = grid.cols;
    let rows = grid.rows;
    if cols < 8 || rows < 6 {
        return;
    }
    let mut zbuf = vec![0.0f32; cols * rows];
    let a = t * 1.15
        + if mouse.inside {
            (mouse.y - 0.5) * 2.5
        } else {
            0.0
        };
    let b = t * 0.68
        + if mouse.inside {
            (mouse.x - 0.5) * 2.5
        } else {
            0.0
        };
    let (sin_a, cos_a) = a.sin_cos();
    let (sin_b, cos_b) = b.sin_cos();
    let lum_chars = b".,-~:;=!*#$@";
    let scale_x = cols as f32 * 0.68;
    let scale_y = rows as f32 * 0.68;

    let mut theta = 0.0f32;
    while theta < TAU {
        let (sin_t, cos_t) = theta.sin_cos();
        let mut phi = 0.0f32;
        while phi < TAU {
            let (sin_p, cos_p) = phi.sin_cos();
            let circle_x = cos_t + 2.0;
            let circle_y = sin_t;

            let x = circle_x * (cos_b * cos_p + sin_a * sin_b * sin_p) - circle_y * cos_a * sin_b;
            let y = circle_x * (sin_b * cos_p - sin_a * cos_b * sin_p) + circle_y * cos_a * cos_b;
            let z = 5.2 + cos_a * circle_x * sin_p + circle_y * sin_a;
            let ooz = 1.0 / z;

            let xp = (cols as f32 * 0.5 + scale_x * ooz * x) as isize;
            let yp = (rows as f32 * 0.5 - scale_y * ooz * y * 0.62) as isize;

            if xp >= 0 && yp >= 0 && (xp as usize) < cols && (yp as usize) < rows {
                let lum = cos_p * cos_t * sin_b - cos_a * cos_t * sin_p - sin_a * sin_t
                    + cos_b * (cos_a * sin_t - cos_t * sin_a * sin_p);
                let idx = yp as usize * cols + xp as usize;
                if ooz > zbuf[idx] {
                    zbuf[idx] = ooz;
                    let li = ((lum * 8.0).clamp(0.0, (lum_chars.len() - 1) as f32)) as usize;
                    let frac = li as f32 / (lum_chars.len() - 1) as f32;
                    let col = Rgb::new(85, 130, 255).lerp(Rgb::new(255, 210, 140), frac);
                    grid.set(xp as usize, yp as usize, lum_chars[li], col);
                }
            }
            phi += 0.08;
        }
        theta += 0.16;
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

fn render_synthwave(grid: &mut CellGrid, t: f32, _seed: u32) {
    grid.clear(Rgb::new(14, 4, 28));
    let cols = grid.cols;
    let rows = grid.rows;
    let horizon = rows / 2;
    let cx = cols as f32 * 0.5;
    let sun_r = (rows as f32 * 0.28).max(4.0);

    for y in 0..horizon {
        for x in 0..cols {
            let dx = (x as f32 - cx) * 0.5;
            let dy = y as f32 - horizon as f32 * 0.72;
            let d = (dx * dx + dy * dy).sqrt();
            if d < sun_r {
                let fy = ((y as f32) / horizon.max(1) as f32).clamp(0.0, 1.0);
                let col = Rgb::new(255, 230, 80).lerp(Rgb::new(255, 45, 145), fy);
                if (y + (t * 1.5) as usize) % 4 != 0 || fy < 0.4 {
                    grid.set(x, y, b'=', col);
                }
            }
        }
    }
    for y in horizon..rows {
        let depth = (y - horizon + 1) as f32 / (rows - horizon).max(1) as f32;
        let line_hit = ((1.0 / depth.max(0.08)) + t * 2.6).fract() < 0.14;
        for x in 0..cols {
            let dx = (x as f32 - cx) / depth.max(0.12);
            let grid_hit = (dx * 0.16).fract().abs() < 0.08;
            if line_hit || grid_hit {
                grid.set(
                    x,
                    y,
                    if line_hit { b'-' } else { b':' },
                    Rgb::new(235, 65, 255).lerp(Rgb::new(65, 235, 255), depth),
                );
            }
        }
    }
}

fn render_cyberpunk(grid: &mut CellGrid, _id: &str, t: f32, seed: u32, _mouse: &MouseState) {
    grid.clear(Rgb::new(6, 4, 16));
    let cols = grid.cols;
    let rows = grid.rows;
    let mut x = 0;
    let mut b_idx = 0i32;
    while x < cols {
        let w = 4 + (hash2(b_idx, 1, seed) * 6.0) as usize;
        let h = (rows as f32 * (0.28 + hash2(b_idx, 2, seed) * 0.56)) as usize;
        let top = rows.saturating_sub(h);
        let accent = if b_idx % 2 == 0 {
            Rgb::new(255, 60, 195)
        } else {
            Rgb::new(55, 235, 255)
        };
        for yy in top..rows {
            for xx in x..(x + w).min(cols) {
                let win = (xx - x) % 2 == 1 && (yy - top) % 2 == 1;
                if win && hash2(xx as i32, yy as i32 + (t * 0.4) as i32, seed) > 0.55 {
                    grid.set(xx, yy, b'#', accent);
                } else {
                    grid.set(xx, yy, b':', Rgb::new(34, 24, 52));
                }
            }
        }
        x += w + 1;
        b_idx += 1;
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
    grid.clear(Rgb::new(8, 13, 24));
    let cols = grid.cols;
    let rows = grid.rows;
    let wind = if mouse.inside {
        (mouse.x - 0.5) * 6.0
    } else {
        1.0
    };
    for x in 0..cols {
        let h = hash2(x as i32, 9, seed);
        if h < 0.58 {
            continue;
        }
        let speed = 10.0 + h * 16.0;
        let len = 3 + (h * 6.0) as usize;
        let head = ((t * speed + h * rows as f32 * 4.0) as usize) % (rows + len + 4);
        for k in 0..len {
            if head >= k {
                let y = head - k;
                if y < rows {
                    let rx = (x as isize + (k as f32 * wind * 0.15) as isize)
                        .clamp(0, cols.saturating_sub(1) as isize)
                        as usize;
                    let fade = 1.0 - k as f32 / len as f32;
                    grid.set(
                        rx,
                        y,
                        if k == 0 { b'|' } else { b'.' },
                        Rgb::new(125, 195, 255).shade(0.3 + 0.7 * fade),
                    );
                }
            }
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
    let mut nodes: Vec<(isize, isize)> = Vec::with_capacity(12);
    for i in 0..12 {
        let nx = (0.12 + hash2(i, 1, seed) * 0.76) * cols as f32 + (t * 0.8 + i as f32).sin() * 2.0;
        let ny = (0.14 + hash2(i, 5, seed) * 0.72) * rows as f32 + (t * 0.6 + i as f32).cos() * 1.5;
        nodes.push((nx as isize, ny as isize));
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
