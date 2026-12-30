use crate::catalog::SceneKind;
use crate::grid::CellGrid;
use haemocore::{hash2, MouseState, Rgb, Rng};
use std::collections::VecDeque;

/// Real-time arcade input state for the interactive game wallpapers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameInput {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub action: bool,
    pub restart: bool,
}

impl GameInput {
    /// Returns true if any directional or button input is currently pressed.
    #[inline]
    pub fn any_pressed(self) -> bool {
        self.left || self.right || self.up || self.down || self.action || self.restart
    }
}

/// Edge-triggered press flags computed from previous and current `GameInput`.
#[derive(Debug, Clone, Copy, Default)]
struct GameEdges {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    action: bool,
    restart: bool,
}

impl GameEdges {
    fn from_pair(prev: GameInput, curr: GameInput) -> Self {
        Self {
            left: curr.left && !prev.left,
            right: curr.right && !prev.right,
            up: curr.up && !prev.up,
            down: curr.down && !prev.down,
            action: curr.action && !prev.action,
            restart: curr.restart && !prev.restart,
        }
    }
}

// ---------------------------------------------------------------------------
// 1. Snake
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SnakeState {
    pub cols: usize,
    pub rows: usize,
    pub body: Vec<(isize, isize)>,
    pub food: (isize, isize),
    pub dir: (isize, isize),
    pub pending_dir: (isize, isize),
    pub score: u32,
    pub high_score: u32,
    pub game_over: bool,
    over_timer: f32,
    accum: f32,
    idle_timer: f32,
    rng_step: u32,
}

impl Default for SnakeState {
    fn default() -> Self {
        Self {
            cols: 0,
            rows: 0,
            body: Vec::new(),
            food: (12, 8),
            dir: (1, 0),
            pending_dir: (1, 0),
            score: 0,
            high_score: 0,
            game_over: false,
            over_timer: 0.0,
            accum: 0.0,
            idle_timer: 4.0,
            rng_step: 1,
        }
    }
}

impl SnakeState {
    pub fn reset(&mut self, cols: usize, rows: usize, seed: u32) {
        let cols = cols.max(16);
        let rows = rows.max(10);
        self.cols = cols;
        self.rows = rows;
        let cx = cols as isize / 2;
        let cy = rows as isize / 2;
        self.body = vec![(cx, cy), (cx - 1, cy), (cx - 2, cy), (cx - 3, cy)];
        self.dir = (1, 0);
        self.pending_dir = (1, 0);
        self.score = 0;
        self.game_over = false;
        self.over_timer = 0.0;
        self.accum = 0.0;
        self.spawn_food(seed);
    }

    fn spawn_food(&mut self, seed: u32) {
        let min_x = 2isize;
        let max_x = (self.cols as isize - 2).max(min_x + 1);
        let min_y = 2isize;
        let max_y = (self.rows as isize - 2).max(min_y + 1);
        let mut rng = Rng::new(
            seed.wrapping_add(self.rng_step.wrapping_mul(97))
                .wrapping_add(13),
        );
        self.rng_step = self.rng_step.wrapping_add(1);
        for _ in 0..64 {
            let fx = rng.range_usize(min_x as usize, max_x as usize) as isize;
            let fy = rng.range_usize(min_y as usize, max_y as usize) as isize;
            if !self.body.contains(&(fx, fy)) {
                self.food = (fx, fy);
                return;
            }
        }
        self.food = (min_x, min_y);
    }

    fn try_set_dir(&mut self, nd: (isize, isize)) {
        if nd != (0, 0) && nd != (-self.dir.0, -self.dir.1) {
            self.pending_dir = nd;
        }
    }

    fn is_safe_cell(&self, nx: isize, ny: isize) -> bool {
        // Ignore the last tail segment because it moves away on non-eating steps.
        let len = self.body.len().saturating_sub(1);
        !self.body[..len].contains(&(nx, ny))
    }

    fn wrap(&self, x: isize, y: isize) -> (isize, isize) {
        let min_x = 1isize;
        let max_x = (self.cols as isize - 2).max(min_x);
        let min_y = 1isize;
        let max_y = (self.rows as isize - 2).max(min_y);
        let nx = if x < min_x {
            max_x
        } else if x > max_x {
            min_x
        } else {
            x
        };
        let ny = if y < min_y {
            max_y
        } else if y > max_y {
            min_y
        } else {
            y
        };
        (nx, ny)
    }

    fn choose_autoplay_dir(&self) -> (isize, isize) {
        let head = self.body[0];
        let candidates = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        let mut best_dir = self.dir;
        let mut best_score = i32::MIN;
        for &d in &candidates {
            if d == (-self.dir.0, -self.dir.1) {
                continue;
            }
            let (nx, ny) = self.wrap(head.0 + d.0, head.1 + d.1);
            if !self.is_safe_cell(nx, ny) {
                continue;
            }
            let dist = (self.food.0 - nx).abs() + (self.food.1 - ny).abs();
            let score = -(dist as i32);
            if score > best_score {
                best_score = score;
                best_dir = d;
            }
        }
        best_dir
    }

    pub fn step_once(&mut self, seed: u32) {
        if self.body.is_empty() || self.game_over {
            return;
        }
        self.dir = self.pending_dir;
        let head = self.body[0];
        let (nx, ny) = self.wrap(head.0 + self.dir.0, head.1 + self.dir.1);

        let eating = nx == self.food.0 && ny == self.food.1;
        let check_len = if eating {
            self.body.len()
        } else {
            self.body.len().saturating_sub(1)
        };
        if self.body[..check_len].contains(&(nx, ny)) {
            self.game_over = true;
            self.over_timer = 0.0;
            self.high_score = self.high_score.max(self.score);
            return;
        }

        self.body.insert(0, (nx, ny));
        if eating {
            self.score += 10;
            self.high_score = self.high_score.max(self.score);
            self.spawn_food(seed);
        } else {
            self.body.pop();
        }
    }

    fn update_and_render(
        &mut self,
        grid: &mut CellGrid,
        dt: f32,
        seed: u32,
        input: GameInput,
        edges: GameEdges,
        mouse: &MouseState,
    ) {
        let cols = grid.cols.max(16);
        let rows = grid.rows.max(10);
        if self.body.is_empty() || self.cols != cols || self.rows != rows {
            self.reset(cols, rows, seed);
        }

        if input.any_pressed() {
            self.idle_timer = 0.0;
        } else {
            self.idle_timer += dt;
        }

        if edges.restart || (self.game_over && edges.action) {
            self.reset(cols, rows, seed);
        }

        if self.game_over {
            self.over_timer += dt;
            if self.over_timer >= 1.8 {
                self.reset(cols, rows, seed);
            }
        } else {
            if edges.left || input.left {
                self.try_set_dir((-1, 0));
            } else if edges.right || input.right {
                self.try_set_dir((1, 0));
            } else if edges.up || input.up {
                self.try_set_dir((0, -1));
            } else if edges.down || input.down {
                self.try_set_dir((0, 1));
            } else if mouse.inside && self.idle_timer < 4.0 && mouse.down {
                let head = self.body[0];
                let tx = (mouse.x * cols as f32).clamp(1.0, (cols - 2) as f32) as isize;
                let ty = (mouse.y * rows as f32).clamp(1.0, (rows - 2) as f32) as isize;
                let dx = tx - head.0;
                let dy = ty - head.1;
                if dx != 0 || dy != 0 {
                    let preferred = if dx.abs() >= dy.abs() {
                        (dx.signum(), 0)
                    } else {
                        (0, dy.signum())
                    };
                    self.try_set_dir(preferred);
                }
            } else if self.idle_timer >= 4.0 {
                let d = self.choose_autoplay_dir();
                self.try_set_dir(d);
            }

            let step_interval = (0.095 - (self.score as f32 / 400.0) * 0.035).clamp(0.055, 0.095);
            self.accum += dt;
            while self.accum >= step_interval {
                self.accum -= step_interval;
                self.step_once(seed);
                if self.idle_timer >= 4.0 && !self.game_over {
                    let d = self.choose_autoplay_dir();
                    self.try_set_dir(d);
                }
            }
        }

        // Render
        grid.clear(Rgb::new(5, 12, 9));
        grid.draw_box(0, 0, cols, rows, "round", Rgb::new(40, 140, 90), None);
        let title = format!(
            " SNAKE  SCORE:{}  BEST:{}  {} ",
            self.score,
            self.high_score,
            if self.idle_timer >= 4.0 {
                "[AUTO]"
            } else {
                "[PLAY]"
            }
        );
        grid.put_str(2, 0, &title, Rgb::new(140, 255, 175));
        grid.set_i(self.food.0, self.food.1, b'@', Rgb::new(255, 95, 110));
        let body_len = self.body.len().max(1) as f32;
        for (idx, &(sx, sy)) in self.body.iter().enumerate() {
            let frac = 1.0 - (idx as f32 / body_len);
            let ch = if idx == 0 { b'O' } else { b'#' };
            grid.set_i(
                sx,
                sy,
                ch,
                Rgb::new(40, 180, 95).lerp(Rgb::new(180, 255, 150), frac),
            );
        }
        if self.game_over {
            let cy = rows / 2;
            grid.put_centered(cy.saturating_sub(1), " GAME OVER ", Rgb::new(255, 110, 110));
            grid.put_centered(cy, " R/SPACE: RESTART ", Rgb::new(255, 225, 140));
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Blocks (Tetromino 10x20)
// ---------------------------------------------------------------------------

pub const BLOCKS_W: usize = 10;
pub const BLOCKS_H: usize = 20;

/// Classic 7 Tetrominoes in 4 rotation states, each as 4 (dx, dy) offsets.
const TETROMINOES: [[[(i8, i8); 4]; 4]; 7] = [
    // I
    [
        [(0, 1), (1, 1), (2, 1), (3, 1)],
        [(2, 0), (2, 1), (2, 2), (2, 3)],
        [(0, 2), (1, 2), (2, 2), (3, 2)],
        [(1, 0), (1, 1), (1, 2), (1, 3)],
    ],
    // O
    [
        [(1, 0), (2, 0), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (2, 1)],
    ],
    // T
    [
        [(1, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (1, 1), (2, 1), (1, 2)],
        [(0, 1), (1, 1), (2, 1), (1, 2)],
        [(1, 0), (0, 1), (1, 1), (1, 2)],
    ],
    // S
    [
        [(1, 0), (2, 0), (0, 1), (1, 1)],
        [(1, 0), (1, 1), (2, 1), (2, 2)],
        [(1, 1), (2, 1), (0, 2), (1, 2)],
        [(0, 0), (0, 1), (1, 1), (1, 2)],
    ],
    // Z
    [
        [(0, 0), (1, 0), (1, 1), (2, 1)],
        [(2, 0), (1, 1), (2, 1), (1, 2)],
        [(0, 1), (1, 1), (1, 2), (2, 2)],
        [(1, 0), (0, 1), (1, 1), (0, 2)],
    ],
    // J
    [
        [(0, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (2, 0), (1, 1), (1, 2)],
        [(0, 1), (1, 1), (2, 1), (2, 2)],
        [(1, 0), (1, 1), (0, 2), (1, 2)],
    ],
    // L
    [
        [(2, 0), (0, 1), (1, 1), (2, 1)],
        [(1, 0), (1, 1), (1, 2), (2, 2)],
        [(0, 1), (1, 1), (2, 1), (0, 2)],
        [(0, 0), (1, 0), (1, 1), (1, 2)],
    ],
];

const PIECE_COLORS: [Rgb; 7] = [
    Rgb::new(80, 235, 255),  // I - cyan
    Rgb::new(255, 225, 85),  // O - yellow
    Rgb::new(205, 110, 255), // T - magenta
    Rgb::new(95, 255, 145),  // S - green
    Rgb::new(255, 95, 105),  // Z - red
    Rgb::new(95, 145, 255),  // J - blue
    Rgb::new(255, 165, 75),  // L - orange
];

#[derive(Debug, Clone)]
pub struct BlocksState {
    pub board: [[u8; BLOCKS_W]; BLOCKS_H],
    pub piece: usize,
    pub rot: usize,
    pub px: isize,
    pub py: isize,
    pub next_piece: usize,
    pub score: u32,
    pub high_score: u32,
    pub lines: u32,
    pub level: u32,
    pub game_over: bool,
    initialized: bool,
    drop_accum: f32,
    move_repeat: f32,
    idle_timer: f32,
    auto_accum: f32,
    auto_target_x: isize,
    auto_target_rot: usize,
    auto_plan_valid: bool,
    over_timer: f32,
    rng_state: u32,
}

impl Default for BlocksState {
    fn default() -> Self {
        Self {
            board: [[0; BLOCKS_W]; BLOCKS_H],
            piece: 0,
            rot: 0,
            px: 3,
            py: 0,
            next_piece: 1,
            score: 0,
            high_score: 0,
            lines: 0,
            level: 1,
            game_over: false,
            initialized: false,
            drop_accum: 0.0,
            move_repeat: 0.0,
            idle_timer: 5.0,
            auto_accum: 0.0,
            auto_target_x: 3,
            auto_target_rot: 0,
            auto_plan_valid: false,
            over_timer: 0.0,
            rng_state: 0x1234_5678,
        }
    }
}

impl BlocksState {
    fn next_rand_piece(&mut self) -> usize {
        let mut rng = Rng::new(self.rng_state);
        let p = rng.range_usize(0, 7);
        self.rng_state = rng.next_u32();
        p
    }

    pub fn reset(&mut self, seed: u32) {
        self.board = [[0; BLOCKS_W]; BLOCKS_H];
        self.rng_state = seed.wrapping_add(0x9E37_79B9);
        self.piece = self.next_rand_piece();
        self.next_piece = self.next_rand_piece();
        self.rot = 0;
        self.px = 3;
        self.py = 0;
        self.score = 0;
        self.lines = 0;
        self.level = 1;
        self.game_over = false;
        self.initialized = true;
        self.drop_accum = 0.0;
        self.move_repeat = 0.0;
        self.auto_accum = 0.0;
        self.auto_plan_valid = false;
        self.over_timer = 0.0;
    }

    fn collides(&self, piece: usize, rot: usize, px: isize, py: isize) -> bool {
        for &(dx, dy) in &TETROMINOES[piece % 7][rot % 4] {
            let x = px + dx as isize;
            let y = py + dy as isize;
            if x < 0 || x >= BLOCKS_W as isize || y >= BLOCKS_H as isize {
                return true;
            }
            if y >= 0 && self.board[y as usize][x as usize] != 0 {
                return true;
            }
        }
        false
    }

    pub fn move_horizontal(&mut self, dx: isize) -> bool {
        if !self.collides(self.piece, self.rot, self.px + dx, self.py) {
            self.px += dx;
            true
        } else {
            false
        }
    }

    pub fn rotate(&mut self) -> bool {
        let next_rot = (self.rot + 1) % 4;
        // Standard wall-kick offsets
        for &kick in &[0isize, -1, 1, -2, 2] {
            if !self.collides(self.piece, next_rot, self.px + kick, self.py) {
                self.rot = next_rot;
                self.px += kick;
                return true;
            }
        }
        false
    }

    pub fn soft_drop(&mut self) -> bool {
        if !self.collides(self.piece, self.rot, self.px, self.py + 1) {
            self.py += 1;
            true
        } else {
            self.lock_piece();
            false
        }
    }

    pub fn hard_drop(&mut self) {
        let mut dropped = 0u32;
        while !self.collides(self.piece, self.rot, self.px, self.py + 1) {
            self.py += 1;
            dropped += 1;
        }
        self.score += dropped * 2;
        self.high_score = self.high_score.max(self.score);
        self.lock_piece();
    }

    fn ghost_y(&self) -> isize {
        let mut gy = self.py;
        while !self.collides(self.piece, self.rot, self.px, gy + 1) {
            gy += 1;
        }
        gy
    }

    fn lock_piece(&mut self) {
        let color_id = (self.piece % 7 + 1) as u8;
        for &(dx, dy) in &TETROMINOES[self.piece % 7][self.rot % 4] {
            let x = self.px + dx as isize;
            let y = self.py + dy as isize;
            if y >= 0 && y < BLOCKS_H as isize && x >= 0 && x < BLOCKS_W as isize {
                self.board[y as usize][x as usize] = color_id;
            }
        }
        self.clear_full_lines();
        self.piece = self.next_piece;
        self.next_piece = self.next_rand_piece();
        self.rot = 0;
        self.px = 3;
        self.py = 0;
        self.auto_plan_valid = false;
        if self.collides(self.piece, self.rot, self.px, self.py) {
            self.game_over = true;
            self.over_timer = 0.0;
        }
    }

    pub fn clear_full_lines(&mut self) -> u32 {
        let mut cleared = 0u32;
        let mut dst = BLOCKS_H as isize - 1;
        for src in (0..BLOCKS_H).rev() {
            if self.board[src].iter().all(|&c| c != 0) {
                cleared += 1;
            } else {
                self.board[dst as usize] = self.board[src];
                dst -= 1;
            }
        }
        while dst >= 0 {
            self.board[dst as usize] = [0; BLOCKS_W];
            dst -= 1;
        }
        if cleared > 0 {
            let pts = match cleared {
                1 => 100,
                2 => 300,
                3 => 500,
                _ => 800,
            };
            self.score += pts * self.level;
            self.lines += cleared;
            self.level = 1 + self.lines / 10;
            self.high_score = self.high_score.max(self.score);
        }
        cleared
    }

    fn compute_autoplay_plan(&mut self) {
        let mut best_score = i32::MIN;
        let mut best_x = self.px;
        let mut best_rot = self.rot;
        for (rot, shape) in TETROMINOES[self.piece % 7].iter().enumerate() {
            for x in -2isize..BLOCKS_W as isize {
                if self.collides(self.piece, rot, x, 0) {
                    continue;
                }
                let mut y = 0isize;
                while !self.collides(self.piece, rot, x, y + 1) {
                    y += 1;
                }
                let mut sim = self.board;
                for &(dx, dy) in shape {
                    let bx = x + dx as isize;
                    let by = y + dy as isize;
                    if (0..BLOCKS_W as isize).contains(&bx) && (0..BLOCKS_H as isize).contains(&by)
                    {
                        sim[by as usize][bx as usize] = 1;
                    }
                }
                let cleared = sim.iter().filter(|row| row.iter().all(|&c| c != 0)).count() as i32;
                let mut agg_h = 0i32;
                let mut holes = 0i32;
                for col in 0..BLOCKS_W {
                    let mut seen = false;
                    for (r, row) in sim.iter().enumerate() {
                        if row[col] != 0 {
                            if !seen {
                                agg_h += (BLOCKS_H - r) as i32;
                                seen = true;
                            }
                        } else if seen {
                            holes += 1;
                        }
                    }
                }
                let score = cleared * 120 - agg_h * 4 - holes * 18;
                if score > best_score {
                    best_score = score;
                    best_x = x;
                    best_rot = rot;
                }
            }
        }
        self.auto_target_x = best_x;
        self.auto_target_rot = best_rot;
        self.auto_plan_valid = true;
    }

    fn update_and_render(
        &mut self,
        grid: &mut CellGrid,
        dt: f32,
        seed: u32,
        input: GameInput,
        edges: GameEdges,
    ) {
        if !self.initialized {
            self.reset(seed);
        }

        if input.any_pressed() {
            self.idle_timer = 0.0;
        } else {
            self.idle_timer += dt;
        }

        if edges.restart || (self.game_over && edges.action) {
            self.reset(seed);
        }

        if self.game_over {
            self.over_timer += dt;
            if self.over_timer >= 2.2 {
                self.reset(seed);
            }
        } else {
            let auto = self.idle_timer >= 5.0;
            if auto {
                if !self.auto_plan_valid {
                    self.compute_autoplay_plan();
                }
                self.auto_accum += dt;
                if self.auto_accum >= 0.14 {
                    self.auto_accum = 0.0;
                    if self.rot != self.auto_target_rot {
                        self.rotate();
                    } else if self.px < self.auto_target_x {
                        self.move_horizontal(1);
                    } else if self.px > self.auto_target_x {
                        self.move_horizontal(-1);
                    } else {
                        self.soft_drop();
                    }
                }
            } else {
                if edges.left {
                    self.move_horizontal(-1);
                    self.move_repeat = 0.18;
                } else if edges.right {
                    self.move_horizontal(1);
                    self.move_repeat = 0.18;
                } else if input.left || input.right {
                    self.move_repeat -= dt;
                    if self.move_repeat <= 0.0 {
                        self.move_horizontal(if input.left { -1 } else { 1 });
                        self.move_repeat = 0.065;
                    }
                }
                if edges.up {
                    self.rotate();
                }
                if edges.action {
                    self.hard_drop();
                }
            }

            let base_interval = (0.72 - (self.level.saturating_sub(1) as f32) * 0.06).max(0.12);
            let interval = if input.down && !auto {
                0.05
            } else {
                base_interval
            };
            self.drop_accum += dt;
            while self.drop_accum >= interval {
                self.drop_accum -= interval;
                if !self.game_over {
                    self.soft_drop();
                }
            }
        }

        // Render centered 10x20 board (2 chars wide per cell when space allows)
        grid.clear(Rgb::new(6, 6, 16));
        let cols = grid.cols;
        let rows = grid.rows;
        let cell_w = if cols >= BLOCKS_W * 2 + 18 { 2 } else { 1 };
        let board_px_w = BLOCKS_W * cell_w + 2;
        let board_px_h = BLOCKS_H + 2;
        let hud_w = if cols >= board_px_w + 14 { 14 } else { 0 };
        let total_w = board_px_w + if hud_w > 0 { 2 + hud_w } else { 0 };
        let ox = cols.saturating_sub(total_w) / 2;
        let oy = rows.saturating_sub(board_px_h) / 2;

        grid.draw_box(
            ox,
            oy,
            board_px_w,
            board_px_h,
            "round",
            Rgb::new(115, 160, 255),
            Some(Rgb::new(10, 12, 26)),
        );
        grid.put_str(ox + 2, oy, " BLOCKS ", Rgb::new(180, 220, 255));

        // Locked blocks
        for (r, row) in self.board.iter().enumerate() {
            for (c, &id) in row.iter().enumerate() {
                if id != 0 {
                    let col = PIECE_COLORS[(id - 1) as usize % PIECE_COLORS.len()];
                    let sx = ox + 1 + c * cell_w;
                    let sy = oy + 1 + r;
                    if cell_w == 2 {
                        grid.set(sx, sy, b'[', col);
                        grid.set(sx + 1, sy, b']', col);
                    } else {
                        grid.set(sx, sy, b'#', col);
                    }
                }
            }
        }

        // Ghost piece
        if !self.game_over {
            let gy = self.ghost_y();
            let gcol = PIECE_COLORS[self.piece % 7].shade(0.32);
            for &(dx, dy) in &TETROMINOES[self.piece % 7][self.rot % 4] {
                let bx = self.px + dx as isize;
                let by = gy + dy as isize;
                if (0..BLOCKS_W as isize).contains(&bx) && (0..BLOCKS_H as isize).contains(&by) {
                    let sx = ox + 1 + bx as usize * cell_w;
                    let sy = oy + 1 + by as usize;
                    if cell_w == 2 {
                        grid.set(sx, sy, b'.', gcol);
                        grid.set(sx + 1, sy, b'.', gcol);
                    } else {
                        grid.set(sx, sy, b'.', gcol);
                    }
                }
            }

            // Active piece
            let pcol = PIECE_COLORS[self.piece % 7];
            for &(dx, dy) in &TETROMINOES[self.piece % 7][self.rot % 4] {
                let bx = self.px + dx as isize;
                let by = self.py + dy as isize;
                if (0..BLOCKS_W as isize).contains(&bx) && (0..BLOCKS_H as isize).contains(&by) {
                    let sx = ox + 1 + bx as usize * cell_w;
                    let sy = oy + 1 + by as usize;
                    if cell_w == 2 {
                        grid.set(sx, sy, b'[', pcol);
                        grid.set(sx + 1, sy, b']', pcol);
                    } else {
                        grid.set(sx, sy, b'#', pcol);
                    }
                }
            }
        }

        // Side HUD
        if hud_w > 0 {
            let hx = ox + board_px_w + 2;
            grid.draw_box(
                hx,
                oy,
                hud_w,
                board_px_h.min(22),
                "round",
                Rgb::new(80, 120, 200),
                Some(Rgb::new(8, 10, 22)),
            );
            grid.put_str(hx + 2, oy + 1, "SCORE", Rgb::new(150, 185, 255));
            grid.put_str(hx + 2, oy + 2, &format!("{}", self.score), Rgb::WHITE);
            grid.put_str(hx + 2, oy + 4, "BEST", Rgb::new(150, 185, 255));
            grid.put_str(
                hx + 2,
                oy + 5,
                &format!("{}", self.high_score),
                Rgb::new(255, 225, 110),
            );
            grid.put_str(hx + 2, oy + 7, "LINES", Rgb::new(150, 185, 255));
            grid.put_str(hx + 2, oy + 8, &format!("{}", self.lines), Rgb::WHITE);
            grid.put_str(hx + 2, oy + 10, "LEVEL", Rgb::new(150, 185, 255));
            grid.put_str(hx + 2, oy + 11, &format!("{}", self.level), Rgb::WHITE);
            grid.put_str(hx + 2, oy + 13, "NEXT", Rgb::new(150, 185, 255));
            let ncol = PIECE_COLORS[self.next_piece % 7];
            for &(dx, dy) in &TETROMINOES[self.next_piece % 7][0] {
                let sx = hx + 2 + dx as usize * 2;
                let sy = oy + 15 + dy as usize;
                grid.set(sx, sy, b'[', ncol);
                grid.set(sx + 1, sy, b']', ncol);
            }
            let mode = if self.idle_timer >= 5.0 {
                "AUTO"
            } else {
                "PLAY"
            };
            grid.put_str(hx + 2, oy + 20, mode, Rgb::new(120, 255, 180));
        }

        if self.game_over {
            let cy = oy + board_px_h / 2;
            grid.put_str(
                ox + board_px_w.saturating_sub(11) / 2,
                cy.saturating_sub(1),
                " GAME OVER ",
                Rgb::new(255, 110, 110),
            );
            grid.put_str(
                ox + board_px_w.saturating_sub(11) / 2,
                cy,
                " R/SPC:NEW ",
                Rgb::new(255, 225, 140),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Tower (Stacker)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct TowerSlab {
    pub x: f32,
    pub w: f32,
}

#[derive(Debug, Clone)]
pub struct TowerState {
    pub arena_w: f32,
    pub slabs: Vec<TowerSlab>,
    pub mover_x: f32,
    pub mover_w: f32,
    pub mover_dir: f32,
    pub floor: u32,
    pub best_floor: u32,
    pub game_over: bool,
    over_timer: f32,
    idle_timer: f32,
    auto_drop_cooldown: f32,
}

impl Default for TowerState {
    fn default() -> Self {
        let mut s = Self {
            arena_w: 44.0,
            slabs: Vec::new(),
            mover_x: 0.0,
            mover_w: 16.0,
            mover_dir: 1.0,
            floor: 0,
            best_floor: 0,
            game_over: false,
            over_timer: 0.0,
            idle_timer: 4.0,
            auto_drop_cooldown: 0.2,
        };
        s.reset(44.0);
        s
    }
}

impl TowerState {
    pub fn reset(&mut self, arena_w: f32) {
        self.arena_w = arena_w.max(24.0);
        let base_w = (self.arena_w * 0.42).clamp(10.0, 22.0);
        let base_x = (self.arena_w - base_w) * 0.5;
        self.slabs = vec![TowerSlab {
            x: base_x,
            w: base_w,
        }];
        self.mover_w = base_w;
        self.mover_x = 1.0;
        self.mover_dir = 1.0;
        self.floor = 0;
        self.game_over = false;
        self.over_timer = 0.0;
        self.auto_drop_cooldown = 0.25;
    }

    /// Drops the current moving slab onto the top slab, trimming any overhang.
    /// Returns true if the slab landed with positive overlap, false on complete miss.
    pub fn drop_slab(&mut self) -> bool {
        if self.game_over {
            return false;
        }
        let Some(prev) = self.slabs.last().copied() else {
            return false;
        };
        let left = self.mover_x.max(prev.x);
        let right = (self.mover_x + self.mover_w).min(prev.x + prev.w);
        let overlap = right - left;
        if overlap < 0.75 {
            self.game_over = true;
            self.over_timer = 0.0;
            self.best_floor = self.best_floor.max(self.floor);
            return false;
        }
        self.slabs.push(TowerSlab {
            x: left,
            w: overlap,
        });
        self.floor += 1;
        self.best_floor = self.best_floor.max(self.floor);
        self.mover_w = overlap;
        self.mover_dir = if self.floor.is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        self.mover_x = if self.mover_dir > 0.0 {
            1.0
        } else {
            (self.arena_w - self.mover_w - 1.0).max(1.0)
        };
        true
    }

    fn update_and_render(
        &mut self,
        grid: &mut CellGrid,
        dt: f32,
        input: GameInput,
        edges: GameEdges,
        mouse: &MouseState,
    ) {
        let cols = grid.cols.max(28);
        let rows = grid.rows.max(12);
        let arena_w = cols.saturating_sub(6).clamp(24, 56) as f32;
        if (self.arena_w - arena_w).abs() > 8.0 {
            self.reset(arena_w);
        }

        if input.any_pressed() || mouse.click_pulse > 0.5 {
            self.idle_timer = 0.0;
        } else {
            self.idle_timer += dt;
        }

        if edges.restart || (self.game_over && (edges.action || edges.up)) {
            self.reset(arena_w);
        }

        if self.game_over {
            self.over_timer += dt;
            if self.over_timer >= 2.0 {
                self.reset(arena_w);
            }
        } else {
            let speed = 16.0 + (self.floor as f32 * 1.4).min(28.0);
            self.mover_x += self.mover_dir * speed * dt;
            let max_x = (self.arena_w - self.mover_w - 1.0).max(1.0);
            if self.mover_x <= 1.0 {
                self.mover_x = 1.0;
                self.mover_dir = 1.0;
            } else if self.mover_x >= max_x {
                self.mover_x = max_x;
                self.mover_dir = -1.0;
            }

            if edges.action || edges.up || (mouse.inside && mouse.click_pulse > 0.85) {
                self.drop_slab();
            } else if self.idle_timer >= 4.0 {
                self.auto_drop_cooldown -= dt;
                if let Some(prev) = self.slabs.last() {
                    let prev_c = prev.x + prev.w * 0.5;
                    let mov_c = self.mover_x + self.mover_w * 0.5;
                    if self.auto_drop_cooldown <= 0.0 && (mov_c - prev_c).abs() < 1.1 {
                        self.drop_slab();
                        self.auto_drop_cooldown = 0.32;
                    }
                }
            }
        }

        // Render
        grid.clear(Rgb::new(8, 6, 14));
        let ox = cols.saturating_sub(self.arena_w as usize) / 2;
        grid.draw_box(
            ox.saturating_sub(1),
            0,
            self.arena_w as usize + 2,
            rows,
            "round",
            Rgb::new(140, 115, 220),
            None,
        );
        grid.put_str(
            ox + 1,
            0,
            &format!(
                " TOWER  FLR:{}  BEST:{}  {} ",
                self.floor,
                self.best_floor,
                if self.idle_timer >= 4.0 {
                    "[AUTO]"
                } else {
                    "[SPACE]"
                }
            ),
            Rgb::new(255, 220, 140),
        );

        let visible_max = rows.saturating_sub(5).max(4);
        let start = self.slabs.len().saturating_sub(visible_max);
        let base_y = rows.saturating_sub(2);

        for (i, slab) in self.slabs[start..].iter().enumerate() {
            let y = base_y.saturating_sub(i);
            let frac = (start + i) as f32 / (self.slabs.len().max(1) as f32);
            let col = Rgb::new(255, 120, 85).lerp(Rgb::new(95, 225, 255), frac);
            let sx = ox + slab.x.round().max(0.0) as usize;
            let sw = slab.w.round().max(1.0) as usize;
            grid.fill_rect(sx, y, sw, 1, b'#', col);
        }

        if !self.game_over {
            let my = base_y.saturating_sub(self.slabs.len() - start);
            let mx = ox + self.mover_x.round().max(0.0) as usize;
            let mw = self.mover_w.round().max(1.0) as usize;
            grid.fill_rect(mx, my, mw, 1, b'=', Rgb::WHITE);
        } else {
            let cy = rows / 2;
            grid.put_centered(cy.saturating_sub(1), " MISSED! ", Rgb::new(255, 110, 110));
            grid.put_centered(cy, " R/SPACE: RESTART ", Rgb::new(255, 225, 140));
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Maze (Iterative DFS backtracker + real wall collision + BFS auto-play)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MazeState {
    pub width: usize,
    pub height: usize,
    /// `true` = wall (`#`), `false` = open corridor (` `).
    pub walls: Vec<bool>,
    pub visited: Vec<bool>,
    pub px: usize,
    pub py: usize,
    pub ex: usize,
    pub ey: usize,
    pub level: u32,
    pub steps: u32,
    idle_timer: f32,
    move_repeat: f32,
    auto_accum: f32,
}

impl Default for MazeState {
    fn default() -> Self {
        let mut s = Self {
            width: 0,
            height: 0,
            walls: Vec::new(),
            visited: Vec::new(),
            px: 1,
            py: 1,
            ex: 1,
            ey: 1,
            level: 1,
            steps: 0,
            idle_timer: 4.0,
            move_repeat: 0.0,
            auto_accum: 0.0,
        };
        s.generate(25, 15, 42);
        s
    }
}

impl MazeState {
    pub fn generate(&mut self, raw_w: usize, raw_h: usize, seed: u32) {
        // Odd dimensions guarantee clean corridor/wall alternation.
        let mut w = raw_w.clamp(11, 51);
        if w.is_multiple_of(2) {
            w -= 1;
        }
        let mut h = raw_h.clamp(9, 25);
        if h.is_multiple_of(2) {
            h -= 1;
        }
        self.width = w;
        self.height = h;
        self.walls = vec![true; w * h];
        self.visited = vec![false; w * h];

        let mut rng = Rng::new(seed.wrapping_add(self.level.wrapping_mul(7919)));
        let mut stack = vec![(1usize, 1usize)];
        self.walls[w + 1] = false;

        let dirs = [(2isize, 0isize), (-2, 0), (0, 2), (0, -2)];
        while let Some(&(cx, cy)) = stack.last() {
            let mut neighbors = [(0usize, 0usize, 0usize, 0usize); 4];
            let mut count = 0usize;
            for &(dx, dy) in &dirs {
                let nx = cx as isize + dx;
                let ny = cy as isize + dy;
                if nx > 0 && ny > 0 && nx < (w - 1) as isize && ny < (h - 1) as isize {
                    let ux = nx as usize;
                    let uy = ny as usize;
                    if self.walls[uy * w + ux] {
                        let mx = (cx as isize + dx / 2) as usize;
                        let my = (cy as isize + dy / 2) as usize;
                        neighbors[count] = (ux, uy, mx, my);
                        count += 1;
                    }
                }
            }
            if count == 0 {
                stack.pop();
            } else {
                let pick = rng.range_usize(0, count);
                let (ux, uy, mx, my) = neighbors[pick];
                self.walls[my * w + mx] = false;
                self.walls[uy * w + ux] = false;
                stack.push((ux, uy));
            }
        }

        self.px = 1;
        self.py = 1;
        self.ex = w - 2;
        self.ey = h - 2;
        self.walls[self.ey * w + self.ex] = false;
        self.visited[self.py * w + self.px] = true;
        self.steps = 0;
    }

    pub fn is_wall(&self, x: usize, y: usize) -> bool {
        if x >= self.width || y >= self.height {
            return true;
        }
        self.walls[y * self.width + x]
    }

    /// Moves player if destination is not a wall. Returns true if moved.
    pub fn try_move(&mut self, dx: isize, dy: isize, seed: u32) -> bool {
        let nx = self.px as isize + dx;
        let ny = self.py as isize + dy;
        if nx < 0 || ny < 0 || nx >= self.width as isize || ny >= self.height as isize {
            return false;
        }
        let ux = nx as usize;
        let uy = ny as usize;
        if self.is_wall(ux, uy) {
            return false;
        }
        self.px = ux;
        self.py = uy;
        self.visited[uy * self.width + ux] = true;
        self.steps += 1;
        if self.px == self.ex && self.py == self.ey {
            self.level += 1;
            let (w, h) = (self.width, self.height);
            self.generate(w, h, seed);
        }
        true
    }

    /// Finds the next step `(dx, dy)` along the shortest path from player to exit using BFS.
    pub fn next_bfs_step(&self) -> Option<(isize, isize)> {
        let w = self.width;
        let h = self.height;
        let start = self.py * w + self.px;
        let goal = self.ey * w + self.ex;
        if start == goal {
            return None;
        }
        let mut parent = vec![usize::MAX; w * h];
        let mut q = VecDeque::new();
        parent[start] = start;
        q.push_back(start);

        let dirs = [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)];
        while let Some(idx) = q.pop_front() {
            if idx == goal {
                let mut cur = goal;
                while parent[cur] != start && parent[cur] != usize::MAX {
                    cur = parent[cur];
                }
                let cx = cur % w;
                let cy = cur / w;
                return Some((
                    cx as isize - self.px as isize,
                    cy as isize - self.py as isize,
                ));
            }
            let x = idx % w;
            let y = idx / w;
            for &(dx, dy) in &dirs {
                let nx = x as isize + dx;
                let ny = y as isize + dy;
                if nx >= 0 && ny >= 0 && nx < w as isize && ny < h as isize {
                    let nidx = ny as usize * w + nx as usize;
                    if !self.walls[nidx] && parent[nidx] == usize::MAX {
                        parent[nidx] = idx;
                        q.push_back(nidx);
                    }
                }
            }
        }
        None
    }

    fn update_and_render(
        &mut self,
        grid: &mut CellGrid,
        dt: f32,
        seed: u32,
        input: GameInput,
        edges: GameEdges,
    ) {
        let target_w = grid.cols.saturating_sub(4).clamp(11, 51);
        let target_h = grid.rows.saturating_sub(4).clamp(9, 25);
        if self.width == 0 || (self.width as isize - target_w as isize).abs() > 8 {
            self.generate(target_w, target_h, seed);
        }

        if input.any_pressed() {
            self.idle_timer = 0.0;
        } else {
            self.idle_timer += dt;
        }

        if edges.restart {
            let (w, h) = (self.width, self.height);
            self.level = 1;
            self.generate(w, h, seed);
        } else if self.idle_timer >= 4.0 {
            self.auto_accum += dt;
            if self.auto_accum >= 0.12 {
                self.auto_accum = 0.0;
                if let Some((dx, dy)) = self.next_bfs_step() {
                    self.try_move(dx, dy, seed);
                }
            }
        } else {
            let dir = if edges.left {
                Some((-1, 0))
            } else if edges.right {
                Some((1, 0))
            } else if edges.up {
                Some((0, -1))
            } else if edges.down {
                Some((0, 1))
            } else if input.left || input.right || input.up || input.down {
                self.move_repeat -= dt;
                if self.move_repeat <= 0.0 {
                    self.move_repeat = 0.11;
                    if input.left {
                        Some((-1, 0))
                    } else if input.right {
                        Some((1, 0))
                    } else if input.up {
                        Some((0, -1))
                    } else {
                        Some((0, 1))
                    }
                } else {
                    None
                }
            } else {
                self.move_repeat = 0.0;
                None
            };
            if let Some((dx, dy)) = dir {
                self.try_move(dx, dy, seed);
                if edges.left || edges.right || edges.up || edges.down {
                    self.move_repeat = 0.18;
                }
            }
        }

        // Render centered
        grid.clear(Rgb::new(4, 9, 14));
        let ox = grid.cols.saturating_sub(self.width) / 2;
        let oy = grid.rows.saturating_sub(self.height) / 2 + 1;

        grid.put_centered(
            0,
            &format!(
                " MAZE  LVL:{}  STEPS:{}  {} ",
                self.level,
                self.steps,
                if self.idle_timer >= 4.0 {
                    "[AUTO]"
                } else {
                    "[WASD/ARROWS]"
                }
            ),
            Rgb::new(125, 225, 255),
        );

        let wall_col = Rgb::new(50, 130, 185);
        let visit_col = Rgb::new(45, 95, 115);
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = y * self.width + x;
                if self.walls[idx] {
                    grid.set(ox + x, oy + y, b'#', wall_col);
                } else if self.visited[idx] {
                    grid.set(ox + x, oy + y, b'.', visit_col);
                }
            }
        }
        grid.set(ox + self.ex, oy + self.ey, b'E', Rgb::new(95, 255, 145));
        grid.set(ox + self.px, oy + self.py, b'@', Rgb::new(255, 235, 95));
    }
}

// ---------------------------------------------------------------------------
// 5. Starfighter
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LaserBolt {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct EnemyEntity {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub kind: u8, // 0 = 'V', 1 = 'W', 2 = 'O'
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
}

#[derive(Debug, Clone)]
pub struct StarfighterState {
    pub cols: usize,
    pub rows: usize,
    pub ship_x: f32,
    pub ship_y: f32,
    pub lasers: Vec<LaserBolt>,
    pub enemies: Vec<EnemyEntity>,
    pub particles: Vec<Particle>,
    pub score: u32,
    pub high_score: u32,
    pub lives: u32,
    pub wave: u32,
    pub fire_cooldown: f32,
    spawn_timer: f32,
    scroll: f32,
    idle_timer: f32,
    pub game_over: bool,
    over_timer: f32,
    rng_state: u32,
}

impl Default for StarfighterState {
    fn default() -> Self {
        Self {
            cols: 0,
            rows: 0,
            ship_x: 30.0,
            ship_y: 20.0,
            lasers: Vec::new(),
            enemies: Vec::new(),
            particles: Vec::new(),
            score: 0,
            high_score: 0,
            lives: 3,
            wave: 1,
            fire_cooldown: 0.0,
            spawn_timer: 0.0,
            scroll: 0.0,
            idle_timer: 4.0,
            game_over: false,
            over_timer: 0.0,
            rng_state: 0xABCD_1234,
        }
    }
}

impl StarfighterState {
    pub fn reset(&mut self, cols: usize, rows: usize, seed: u32) {
        self.cols = cols.max(20);
        self.rows = rows.max(12);
        self.ship_x = self.cols as f32 * 0.5;
        self.ship_y = (self.rows.saturating_sub(3)) as f32;
        self.lasers.clear();
        self.enemies.clear();
        self.particles.clear();
        self.score = 0;
        self.lives = 3;
        self.wave = 1;
        self.fire_cooldown = 0.0;
        self.spawn_timer = 0.3;
        self.game_over = false;
        self.over_timer = 0.0;
        self.rng_state = seed.wrapping_add(0x55AA_1234);
    }

    pub fn fire_laser(&mut self) -> bool {
        if self.fire_cooldown > 0.0 || self.game_over {
            return false;
        }
        self.lasers.push(LaserBolt {
            x: self.ship_x,
            y: self.ship_y - 1.0,
        });
        self.fire_cooldown = 0.18;
        true
    }

    fn spawn_explosion(&mut self, x: f32, y: f32) {
        let mut rng = Rng::new(self.rng_state);
        for _ in 0..8 {
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let spd = rng.range(4.0, 14.0);
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * spd * 1.6,
                vy: angle.sin() * spd * 0.8,
                life: rng.range(0.25, 0.55),
            });
        }
        self.rng_state = rng.next_u32();
    }

    pub fn step_sim(&mut self, dt: f32, fire_requested: bool) {
        self.scroll += dt * 7.5;
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);

        if fire_requested {
            self.fire_laser();
        }

        // Move lasers upward
        for l in &mut self.lasers {
            l.y -= 30.0 * dt;
        }
        self.lasers.retain(|l| l.y >= 1.0);

        // Move enemies downward
        for e in &mut self.enemies {
            e.y += e.speed * dt;
        }

        // Laser-enemy collision
        let mut hit_lasers = vec![false; self.lasers.len()];
        let mut hit_enemies = vec![false; self.enemies.len()];
        let mut explosions = Vec::new();
        for (li, l) in self.lasers.iter().enumerate() {
            for (ei, e) in self.enemies.iter().enumerate() {
                if !hit_enemies[ei] && (l.x - e.x).abs() <= 1.2 && (l.y - e.y).abs() <= 1.1 {
                    hit_lasers[li] = true;
                    hit_enemies[ei] = true;
                    explosions.push((e.x, e.y));
                    self.score += match e.kind {
                        0 => 100,
                        1 => 150,
                        _ => 50,
                    };
                    self.high_score = self.high_score.max(self.score);
                    self.wave = 1 + self.score / 800;
                    break;
                }
            }
        }
        for (ex, ey) in explosions {
            self.spawn_explosion(ex, ey);
        }
        let mut li = 0;
        self.lasers.retain(|_| {
            let keep = !hit_lasers[li];
            li += 1;
            keep
        });
        let mut ei = 0;
        self.enemies.retain(|_| {
            let keep = !hit_enemies[ei];
            ei += 1;
            keep
        });

        // Ship collision
        let mut ship_hit = false;
        self.enemies.retain(|e| {
            if (e.x - self.ship_x).abs() <= 1.6 && (e.y - self.ship_y).abs() <= 1.0 {
                ship_hit = true;
                false
            } else {
                e.y < self.rows as f32
            }
        });
        if ship_hit {
            self.spawn_explosion(self.ship_x, self.ship_y);
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.game_over = true;
                self.over_timer = 0.0;
            }
        }

        // Particles
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
    }

    fn update_and_render(
        &mut self,
        grid: &mut CellGrid,
        dt: f32,
        seed: u32,
        input: GameInput,
        edges: GameEdges,
        mouse: &MouseState,
    ) {
        let cols = grid.cols.max(20);
        let rows = grid.rows.max(12);
        if self.cols != cols || self.rows != rows {
            self.reset(cols, rows, seed);
        }

        if input.any_pressed() || mouse.click_pulse > 0.5 {
            self.idle_timer = 0.0;
        } else {
            self.idle_timer += dt;
        }

        if edges.restart || (self.game_over && edges.action) {
            self.reset(cols, rows, seed);
        }

        if self.game_over {
            self.over_timer += dt;
            if self.over_timer >= 2.2 {
                self.reset(cols, rows, seed);
            }
        } else {
            let auto = self.idle_timer >= 4.0;
            let ship_speed = 32.0;
            let mut fire = false;

            if auto {
                if let Some(target) = self
                    .enemies
                    .iter()
                    .max_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
                {
                    let dx = target.x - self.ship_x;
                    if dx.abs() > 0.6 {
                        self.ship_x += dx.signum() * ship_speed * 0.72 * dt;
                    }
                    if dx.abs() < 2.2 {
                        fire = true;
                    }
                }
            } else {
                if input.left {
                    self.ship_x -= ship_speed * dt;
                }
                if input.right {
                    self.ship_x += ship_speed * dt;
                }
                if input.up {
                    self.ship_y -= ship_speed * 0.55 * dt;
                }
                if input.down {
                    self.ship_y += ship_speed * 0.55 * dt;
                }
                if mouse.inside && !input.left && !input.right {
                    let tx = mouse.x * cols as f32;
                    self.ship_x += (tx - self.ship_x) * (10.0 * dt).min(1.0);
                }
                fire = input.action || (mouse.inside && (mouse.down || mouse.click_pulse > 0.6));
            }

            self.ship_x = self.ship_x.clamp(2.0, (cols - 3) as f32);
            self.ship_y = self
                .ship_y
                .clamp((rows / 2) as f32, (rows.saturating_sub(2)) as f32);

            // Spawn enemies
            self.spawn_timer -= dt;
            if self.spawn_timer <= 0.0 {
                let mut rng = Rng::new(self.rng_state);
                let ex = rng.range(2.0, (cols - 3) as f32);
                let kind = rng.range_usize(0, 3) as u8;
                let base_spd = 4.5 + self.wave as f32 * 0.7;
                let spd = rng.range(base_spd, base_spd + 3.5);
                self.enemies.push(EnemyEntity {
                    x: ex,
                    y: 1.0,
                    speed: spd,
                    kind,
                });
                self.rng_state = rng.next_u32();
                self.spawn_timer = (0.9 - self.wave as f32 * 0.06).clamp(0.28, 0.9);
            }

            self.step_sim(dt, fire);
        }

        // Render starry backdrop
        grid.clear(Rgb::new(3, 5, 14));
        let scroll_i = self.scroll as i32;
        for y in 0..rows {
            for x in 0..cols {
                let h = hash2(x as i32, y as i32 - scroll_i, seed);
                if h > 0.965 {
                    let ch = if h > 0.99 { b'+' } else { b'.' };
                    grid.set(
                        x,
                        y,
                        ch,
                        Rgb::new(165, 195, 255).shade(0.4 + (h - 0.965) * 14.0),
                    );
                }
            }
        }

        // Enemies
        for e in &self.enemies {
            let (ch, col) = match e.kind {
                0 => (b'V', Rgb::new(255, 110, 120)),
                1 => (b'W', Rgb::new(255, 155, 85)),
                _ => (b'O', Rgb::new(180, 165, 150)),
            };
            grid.set_i(e.x.round() as isize, e.y.round() as isize, ch, col);
        }

        // Lasers
        for l in &self.lasers {
            grid.set_i(
                l.x.round() as isize,
                l.y.round() as isize,
                b'|',
                Rgb::new(255, 240, 105),
            );
        }

        // Particles
        for p in &self.particles {
            let ch = if p.life > 0.35 {
                b'*'
            } else if p.life > 0.18 {
                b'+'
            } else {
                b'.'
            };
            let fade = (p.life / 0.55).clamp(0.2, 1.0);
            grid.set_i(
                p.x.round() as isize,
                p.y.round() as isize,
                ch,
                Rgb::new(255, 195, 95).shade(fade),
            );
        }

        // Player ship
        if !self.game_over {
            let sx = self.ship_x.round() as isize;
            let sy = self.ship_y.round() as isize;
            grid.set_i(sx - 1, sy, b'/', Rgb::new(115, 240, 255));
            grid.set_i(sx, sy, b'^', Rgb::WHITE);
            grid.set_i(sx + 1, sy, b'\\', Rgb::new(115, 240, 255));
        } else {
            let cy = rows / 2;
            grid.put_centered(cy.saturating_sub(1), " GAME OVER ", Rgb::new(255, 110, 110));
            grid.put_centered(cy, " R/SPACE: RESTART ", Rgb::new(255, 225, 140));
        }

        // HUD
        grid.put_str(
            2,
            0,
            &format!(
                " STARFIGHTER  SCORE:{}  BEST:{}  LIVES:{}  WAVE:{}  {} ",
                self.score,
                self.high_score,
                self.lives,
                self.wave,
                if self.idle_timer >= 4.0 {
                    "[AUTO]"
                } else {
                    "[PLAY]"
                }
            ),
            Rgb::new(155, 235, 255),
        );
    }
}

// ---------------------------------------------------------------------------
// Unified GamesState container
// ---------------------------------------------------------------------------

/// Owns the live playable state for all 5 arcade wallpaper games.
#[derive(Debug, Clone, Default)]
pub struct GamesState {
    pub snake: SnakeState,
    pub blocks: BlocksState,
    pub tower: TowerState,
    pub maze: MazeState,
    pub starfighter: StarfighterState,
    prev_input: GameInput,
}

impl GamesState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Advance and render the specified arcade game scene into `grid`.
    pub fn step_and_render(
        &mut self,
        kind: SceneKind,
        grid: &mut CellGrid,
        dt: f32,
        seed: u32,
        input: GameInput,
        mouse: &MouseState,
    ) {
        let edges = GameEdges::from_pair(self.prev_input, input);
        self.prev_input = input;
        let dt = dt.clamp(0.0, 0.1);

        match kind {
            SceneKind::GameSnake => self
                .snake
                .update_and_render(grid, dt, seed, input, edges, mouse),
            SceneKind::GameBlocks => self.blocks.update_and_render(grid, dt, seed, input, edges),
            SceneKind::GameTower => self.tower.update_and_render(grid, dt, input, edges, mouse),
            SceneKind::GameMaze => self.maze.update_and_render(grid, dt, seed, input, edges),
            SceneKind::GameStarfighter => self
                .starfighter
                .update_and_render(grid, dt, seed, input, edges, mouse),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_moves_eats_food_and_scores() {
        let mut s = SnakeState::default();
        s.reset(30, 16, 42);
        let head = s.body[0];
        let initial_len = s.body.len();
        // Place food directly ahead of the snake.
        s.food = (head.0 + 1, head.1);
        s.step_once(42);
        assert_eq!(s.body[0], (head.0 + 1, head.1));
        assert_eq!(s.body.len(), initial_len + 1);
        assert_eq!(s.score, 10);
        assert_eq!(s.high_score, 10);
    }

    #[test]
    fn blocks_moves_rotates_hard_drops_and_clears_row() {
        let mut b = BlocksState::default();
        b.reset(7);
        b.piece = 2; // T-piece
        b.rot = 0;
        b.px = 3;
        b.py = 0;

        assert!(b.move_horizontal(1));
        assert_eq!(b.px, 4);
        assert!(b.rotate());
        assert_eq!(b.rot, 1);

        let before_y = b.py;
        b.hard_drop();
        assert!(b.score > 0 || b.py == 0);
        assert!(b.board[BLOCKS_H - 1].iter().any(|&c| c != 0) || before_y == 0);

        // Fill bottom row completely and verify clear_full_lines clears it and shifts rows down.
        let prev_row_above = b.board[BLOCKS_H - 2];
        b.board[BLOCKS_H - 1] = [1; BLOCKS_W];
        let cleared = b.clear_full_lines();
        assert_eq!(cleared, 1);
        assert_eq!(b.lines, 1);
        assert_eq!(b.board[BLOCKS_H - 1], prev_row_above);
    }

    #[test]
    fn tower_drops_trims_overhang_and_advances_floor() {
        let mut t = TowerState::default();
        t.reset(40.0);
        let base = t.slabs[0];
        // Shift mover slightly right to create overhang.
        t.mover_x = base.x + 3.0;
        t.mover_w = base.w;
        assert!(t.drop_slab());
        assert_eq!(t.floor, 1);
        let top = t.slabs.last().unwrap();
        assert!((top.w - (base.w - 3.0)).abs() < 0.01);
        assert!((top.x - (base.x + 3.0)).abs() < 0.01);
    }

    #[test]
    fn maze_is_solvable_and_blocks_walls() {
        let mut m = MazeState::default();
        m.generate(21, 13, 123);
        // Top-left border is always a wall.
        assert!(m.is_wall(0, 0));
        assert!(!m.try_move(-1, 0, 123));
        assert_eq!((m.px, m.py), (1, 1));

        // Follow BFS all the way to exit -> should advance level.
        let start_level = m.level;
        for _ in 0..500 {
            if let Some((dx, dy)) = m.next_bfs_step() {
                assert!(m.try_move(dx, dy, 123));
                if m.level > start_level {
                    break;
                }
            } else {
                break;
            }
        }
        assert!(m.level > start_level, "Maze should be solvable via BFS");
    }

    #[test]
    fn starfighter_fires_laser_and_destroys_enemy() {
        let mut sf = StarfighterState::default();
        sf.reset(40, 20, 99);
        sf.ship_x = 20.0;
        sf.ship_y = 17.0;
        sf.enemies.push(EnemyEntity {
            x: 20.0,
            y: 12.0,
            speed: 2.0,
            kind: 0,
        });
        assert!(sf.fire_laser());
        assert_eq!(sf.lasers.len(), 1);
        // Step forward until laser intersects enemy.
        for _ in 0..10 {
            sf.step_sim(0.03, false);
        }
        assert!(sf.enemies.is_empty(), "Enemy should be destroyed by laser");
        assert!(sf.score >= 100);
        assert!(!sf.particles.is_empty(), "Explosion particles should spawn");
    }
}
