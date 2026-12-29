use crate::grid::CellGrid;
use haemocore::{MouseState, PetKind, Rgb};

/// Interactive ASCII desktop pet overlay supporting cat and goldfish companions.
#[derive(Debug, Clone)]
pub struct PetOverlay {
    pub kind: PetKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_right: bool,
    pub idle_sec: f32,
    pub sleep_blend: f32,
    pub react_pulse: f32,
}

impl Default for PetOverlay {
    fn default() -> Self {
        Self::new(PetKind::None)
    }
}

impl PetOverlay {
    pub fn new(kind: PetKind) -> Self {
        Self {
            kind,
            x: 0.78,
            y: 0.82,
            vx: 0.0,
            vy: 0.0,
            facing_right: true,
            idle_sec: 0.0,
            sleep_blend: 0.0,
            react_pulse: 0.0,
        }
    }

    pub fn set_kind(&mut self, kind: PetKind) {
        self.kind = kind;
    }

    /// Advance pet physics and autonomous behavior.
    pub fn update(&mut self, dt: f32, mouse: &MouseState, is_night: bool) {
        if self.kind == PetKind::None {
            return;
        }
        let dt = dt.clamp(0.0, 0.1);
        if mouse.click_pulse > 0.25 {
            self.react_pulse = 1.0;
            self.idle_sec = 0.0;
        } else {
            self.react_pulse = (self.react_pulse - dt * 1.4).max(0.0);
        }

        if mouse.inside {
            self.idle_sec = 0.0;
            let dx = mouse.x - self.x;
            let dy = match self.kind {
                PetKind::Cat => 0.86 - self.y, // Cat walks along the bottom edge
                PetKind::Goldfish => mouse.y - self.y,
                PetKind::None => 0.0,
            };
            let target_vx = (dx * 1.8).clamp(-0.35, 0.35);
            let target_vy = (dy * 1.6).clamp(-0.25, 0.25);
            self.vx += (target_vx - self.vx) * (dt * 4.0).min(1.0);
            self.vy += (target_vy - self.vy) * (dt * 4.0).min(1.0);
        } else {
            self.idle_sec += dt;
            self.vx *= (1.0 - dt * 2.5).max(0.0);
            self.vy *= (1.0 - dt * 2.5).max(0.0);
        }

        self.x = (self.x + self.vx * dt).clamp(0.08, 0.92);
        self.y = (self.y + self.vy * dt).clamp(0.12, 0.92);
        if self.vx.abs() > 0.015 {
            self.facing_right = self.vx > 0.0;
        }

        let sleeping = self.idle_sec > 8.0 || is_night;
        let target_sleep = if sleeping && self.react_pulse <= 0.1 {
            1.0
        } else {
            0.0
        };
        self.sleep_blend += (target_sleep - self.sleep_blend) * (dt * 1.5).min(1.0);
    }

    /// Render the active pet onto `grid`.
    pub fn render(&self, grid: &mut CellGrid, time: f32) {
        if self.kind == PetKind::None || grid.cols < 16 || grid.rows < 8 {
            return;
        }
        let cx = (self.x * grid.cols as f32).round() as isize;
        let cy = (self.y * grid.rows as f32).round() as isize;
        let blink = ((time * 0.7).sin() > 0.96) || self.sleep_blend > 0.5;

        match self.kind {
            PetKind::Cat => {
                let fur = Rgb::new(240, 210, 170);
                let accent = Rgb::new(255, 160, 120);
                let sleeping = self.sleep_blend > 0.5;
                let tail_wag = if ((time * 4.0).sin()) > 0.0 { "~" } else { "-" };

                let sprite: [&str; 4] = if sleeping {
                    ["   zZ    ", "  /\\_/\\  ", " ( -.- ) ", "  >___<~ "]
                } else if self.react_pulse > 0.2 {
                    ["  \\o/ !  ", "  /\\_/\\  ", " ( ^.^ ) ", "  > ^ <~ "]
                } else if self.facing_right {
                    let eyes = if blink { "-.-" } else { "o.o" };
                    if eyes == "-.-" {
                        [
                            "  /\\_/\\  ",
                            " ( -.- ) ",
                            "  > ^ <  ",
                            if tail_wag == "~" {
                                " ~(___)  "
                            } else {
                                " -(___)  "
                            },
                        ]
                    } else {
                        [
                            "  /\\_/\\  ",
                            " ( o.o ) ",
                            "  > ^ <  ",
                            if tail_wag == "~" {
                                " ~(___)  "
                            } else {
                                " -(___)  "
                            },
                        ]
                    }
                } else {
                    [
                        "  /\\_/\\  ",
                        if blink { " ( -.- ) " } else { " ( o.o ) " },
                        "  > ^ <  ",
                        if tail_wag == "~" {
                            "  (___)~ "
                        } else {
                            "  (___)- "
                        },
                    ]
                };

                let start_x = cx - 4;
                let start_y = cy - 2;
                for (ry, line) in sprite.iter().enumerate() {
                    for (rx, ch) in line.bytes().enumerate() {
                        if ch != b' ' {
                            let col = if ch == b'!' || ch == b'z' || ch == b'Z' || ch == b'^' {
                                accent
                            } else {
                                fur
                            };
                            grid.set_i(start_x + rx as isize, start_y + ry as isize, ch, col);
                        }
                    }
                }
            }
            PetKind::Goldfish => {
                let gold = Rgb::new(255, 168, 56);
                let fin = Rgb::new(255, 224, 150);
                let bubble_c = Rgb::new(150, 225, 255);
                let wag = ((time * 6.0).sin() > 0.0) as usize;
                let bob = (time * 2.2).sin().round() as isize;

                let lines: [&str; 3] = if self.facing_right {
                    if wag == 0 {
                        ["  ><((o>", "  ~~  ~ ", "        "]
                    } else {
                        ["  ><((o>", "   ~ ~~ ", "        "]
                    }
                } else if wag == 0 {
                    [" <o))>< ", "  ~  ~~ ", "        "]
                } else {
                    [" <o))>< ", " ~~ ~   ", "        "]
                };

                let start_x = cx - 4;
                let start_y = cy - 1 + bob;
                for (ry, line) in lines.iter().enumerate() {
                    for (rx, ch) in line.bytes().enumerate() {
                        if ch != b' ' {
                            let col = if ch == b'~' {
                                fin.shade(0.75)
                            } else if ch == b'o' {
                                if blink {
                                    fin
                                } else {
                                    Rgb::WHITE
                                }
                            } else {
                                gold
                            };
                            grid.set_i(start_x + rx as isize, start_y + ry as isize, ch, col);
                        }
                    }
                }

                // Rising ambient bubbles
                let bx = if self.facing_right { cx + 4 } else { cx - 4 };
                let phase = (time * 2.0) % 3.0;
                let by = start_y - 1 - phase as isize;
                grid.set_i(bx, by, b'o', bubble_c);
                if self.react_pulse > 0.2 {
                    grid.set_i(bx + 1, by - 1, b'O', bubble_c);
                }
            }
            PetKind::None => {}
        }
    }
}
