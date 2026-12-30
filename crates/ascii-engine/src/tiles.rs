use crate::font::{big_text_width, draw_big_text, BIG_TEXT_HEIGHT};
use crate::grid::CellGrid;
use chrono::{Datelike, Local, NaiveDate, Timelike};
use haemocore::{hash2, BgSpec, LayoutDoc, LiveData, MouseState, Rgb, TileSpec, TileType};

/// Normalized bounding box (`0.0..=1.0`) of a rendered tile for hit-testing/drag/resize.
#[derive(Debug, Clone, PartialEq)]
pub struct TileBox {
    pub id: String,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl TileBox {
    #[inline]
    pub fn contains(&self, nx: f32, ny: f32) -> bool {
        nx >= self.x0 && nx <= self.x1 && ny >= self.y0 && ny <= self.y1
    }
}

/// Render a full `LayoutDoc` (background + all tiles) into `grid` and return normalized `TileBox` bounds.
pub fn render_layout(
    grid: &mut CellGrid,
    layout: &LayoutDoc,
    time: f32,
    live: &LiveData,
    mouse: &MouseState,
) -> Vec<TileBox> {
    render_bg(grid, &layout.bg, time, mouse);
    render_tiles_overlay(grid, layout, time, live)
}

/// Render all tiles from `layout` transparently on top of whatever wallpaper is already
/// drawn in `grid` (without clearing or overwriting the scene background).
pub fn render_tiles_overlay(
    grid: &mut CellGrid,
    layout: &LayoutDoc,
    time: f32,
    live: &LiveData,
) -> Vec<TileBox> {
    let mut boxes = Vec::with_capacity(layout.tiles.len());
    for tile in &layout.tiles {
        let b = render_tile(grid, tile, time, live);
        boxes.push(b);
    }
    boxes
}

/// Render any of the 7 AsciiLive tile-layout background styles.
pub fn render_bg(grid: &mut CellGrid, bg: &BgSpec, time: f32, mouse: &MouseState) {
    let c1 = Rgb::from_hex(&bg.color1).unwrap_or(Rgb::new(6, 9, 18));
    let c2 = Rgb::from_hex(&bg.color2).unwrap_or(Rgb::new(25, 48, 85));
    let dim = bg.dim.clamp(0.05, 1.0);
    let cols = grid.cols;
    let rows = grid.rows;
    grid.clear(c1);

    let style = bg.style.trim().to_ascii_lowercase();
    match style.as_str() {
        "leer" => {}
        "verlauf" => {
            let ramp = b" .:-=+*#";
            for y in 0..rows {
                let fy = y as f32 / rows.max(1) as f32;
                let base_c = c1.lerp(c2, fy).shade(dim + 0.25);
                for x in 0..cols {
                    let fx = x as f32 / cols.max(1) as f32;
                    let w = 0.5 + 0.5 * (fx * 5.0 + fy * 3.0 + time * 0.6).sin();
                    let idx = ((w * (ramp.len() - 1) as f32).round() as usize).min(ramp.len() - 1);
                    if idx > 0 {
                        grid.set(x, y, ramp[idx], base_c);
                    }
                }
            }
        }
        "punkte" => {
            let dot_c = c2.lerp(Rgb::WHITE, 0.25).shade(dim);
            for y in (0..rows).step_by(2) {
                for x in (0..cols).step_by(4) {
                    let pulse =
                        0.55 + 0.45 * ((x as f32 * 0.23 + y as f32 * 0.19) + time * 1.4).sin();
                    let ch = if pulse > 0.85 { b'+' } else { b'.' };
                    grid.set(x, y, ch, dot_c.shade(pulse));
                }
            }
        }
        "regen" => {
            let drop_c = c2.lerp(Rgb::new(140, 200, 255), 0.45).shade(dim + 0.15);
            for x in 0..cols {
                let h = hash2(x as i32, 7, 101);
                if h < 0.72 {
                    continue;
                }
                let speed = 5.0 + h * 14.0;
                let len = 2 + ((h * 5.0) as usize);
                let head = ((time * speed + h * rows as f32 * 3.0) as usize) % (rows + len + 4);
                for k in 0..len {
                    if head >= k {
                        let y = head - k;
                        if y < rows {
                            let fade = 1.0 - k as f32 / len as f32;
                            let ch = if k == 0 { b'|' } else { b'.' };
                            grid.set(x, y, ch, drop_c.shade(0.45 + 0.55 * fade));
                        }
                    }
                }
            }
        }
        "wellen" => {
            let wave_c = c2.lerp(Rgb::new(160, 140, 255), 0.35).shade(dim + 0.2);
            for y in 0..rows {
                let fy = y as f32 / rows.max(1) as f32;
                for x in 0..cols {
                    let fx = x as f32 / cols.max(1) as f32;
                    let w1 = (fx * 10.0 + time * 1.4).sin() * 0.08;
                    let w2 = (fx * 6.0 - time * 0.9 + fy * 4.0).cos() * 0.05;
                    let d = (fy - (0.5 + w1 + w2)).abs();
                    if d < 0.028 {
                        grid.set(x, y, b'~', wave_c.shade(1.0));
                    } else if d < 0.09 {
                        grid.set(x, y, b'-', wave_c.shade(0.55));
                    } else if (x + y * 3) % 17 == 0 && hash2(x as i32, y as i32, 33) > 0.7 {
                        grid.set(x, y, b'.', wave_c.shade(0.35));
                    }
                }
            }
        }
        "matrix" => {
            let head_c = c2.lerp(Rgb::WHITE, 0.55);
            let trail_c = c2.lerp(Rgb::new(40, 220, 100), 0.35).shade(dim + 0.15);
            let glyphs = b"0123456789ABCDEF+-*/=<>";
            for x in (0..cols).step_by(2) {
                let h = hash2(x as i32, 13, 777);
                let speed = 3.0 + h * 9.0;
                let len = 5 + (h * 10.0) as usize;
                let head = ((time * speed + h * rows as f32 * 4.0) as usize) % (rows + len + 6);
                for k in 0..len {
                    if head >= k {
                        let y = head - k;
                        if y < rows {
                            let idx =
                                ((x * 3 + y * 7 + (time * 4.0) as usize) % glyphs.len()) as usize;
                            let fade = 1.0 - k as f32 / len as f32;
                            let col = if k == 0 {
                                head_c
                            } else {
                                trail_c.shade(0.25 + 0.75 * fade)
                            };
                            grid.set(x, y, glyphs[idx], col);
                        }
                    }
                }
            }
        }
        _ => {
            // Default: "sterne"
            let star_c = c2.lerp(Rgb::WHITE, 0.45).shade(dim + 0.25);
            for y in 0..rows {
                for x in 0..cols {
                    let h = hash2(x as i32, y as i32, 4242);
                    if h > 0.968 {
                        let twinkle = 0.5 + 0.5 * (time * (1.2 + h * 3.0) + h * 40.0).sin();
                        let ch = if h > 0.994 && twinkle > 0.75 {
                            b'*'
                        } else if h > 0.985 {
                            b'+'
                        } else {
                            b'.'
                        };
                        grid.set(x, y, ch, star_c.shade(0.45 + 0.55 * twinkle));
                    }
                }
            }
            if mouse.inside {
                let mx = (mouse.x * cols as f32) as isize;
                let my = (mouse.y * rows as f32) as isize;
                grid.blend_set_i(mx, my, b'+', c2.lerp(Rgb::WHITE, 0.7), 0.4);
            }
        }
    }
}

fn render_tile(grid: &mut CellGrid, tile: &TileSpec, time: f32, live: &LiveData) -> TileBox {
    let fg = Rgb::from_hex(&tile.color).unwrap_or(Rgb::new(216, 236, 255));
    let accent = Rgb::from_hex(&tile.accent).unwrap_or(Rgb::new(94, 194, 255));
    let now = Local::now();

    let mut lines: Vec<String> = Vec::new();
    let mut is_big_clock = false;
    let mut big_text = String::new();
    let mut spectrum_bars: Option<(usize, usize)> = None;

    match tile.tile_type {
        TileType::Clock => {
            let h24 = tile.get_bool("h24", true);
            let show_sec = tile.get_bool("seconds", true);
            let style = tile.get_str("style", "block");
            let hour = if h24 {
                now.hour()
            } else {
                let h = now.hour() % 12;
                if h == 0 {
                    12
                } else {
                    h
                }
            };
            let formatted = if show_sec {
                format!("{:02}:{:02}:{:02}", hour, now.minute(), now.second())
            } else {
                format!("{:02}:{:02}", hour, now.minute())
            };
            if style == "block" && grid.cols >= 52 {
                is_big_clock = true;
                big_text = formatted;
            } else {
                lines.push(formatted);
            }
        }
        TileType::Date => {
            let fmt = tile.get_str("format", "weekdayDate");
            let s = match fmt {
                "iso" => now.format("%Y-%m-%d").to_string(),
                "short" => now.format("%d.%m.%Y").to_string(),
                _ => now.format("%A, %d %B %Y").to_string(),
            };
            lines.push(s);
        }
        TileType::Text => {
            let raw = tile.get_str("text", "HaemoASCII");
            for part in raw.split('|') {
                lines.push(part.to_string());
            }
        }
        TileType::Calendar => {
            let month_title = now.format("%B %Y").to_string();
            lines.push(month_title);
            lines.push("Mo Tu We Th Fr Sa Su".to_string());
            let first =
                NaiveDate::from_ymd_opt(now.year(), now.month(), 1).unwrap_or(now.date_naive());
            let start_col = first.weekday().num_days_from_monday() as usize;
            let days_in_month = days_in_month(now.year(), now.month());
            let today = now.day();

            let mut row = String::new();
            for _ in 0..start_col {
                row.push_str("   ");
            }
            for d in 1..=days_in_month {
                if d == today {
                    if d < 10 {
                        row.push_str(&format!("{d}* "));
                    } else {
                        row.push_str(&format!("[{d}]"));
                    }
                } else {
                    row.push_str(&format!("{d:2} "));
                }
                if (start_col + d as usize).is_multiple_of(7) {
                    lines.push(row.trim_end().to_string());
                    row.clear();
                }
            }
            if !row.trim().is_empty() {
                lines.push(row.trim_end().to_string());
            }
        }
        TileType::Weather => {
            let unit = tile.get_str("unit", "c");
            let temp = if unit.eq_ignore_ascii_case("f") {
                format!("{:.0}F", live.weather.temp_c * 9.0 / 5.0 + 32.0)
            } else {
                format!("{:.0}C", live.weather.temp_c)
            };
            lines.push(format!("{}  {}", live.weather.location, temp));
            lines.push(live.weather.condition.clone());
            if tile.get_bool("forecast", true) {
                let f = format!(
                    "D1 {:>2.0}/{:<2.0}  D2 {:>2.0}/{:<2.0}",
                    live.weather.forecast_high_c[0],
                    live.weather.forecast_low_c[0],
                    live.weather.forecast_high_c[1],
                    live.weather.forecast_low_c[1],
                );
                lines.push(f);
            }
        }
        TileType::Countdown => {
            let label = tile.get_str("label", "Target");
            let target_str = tile.get_str("target", "2027-01-01");
            lines.push(label.to_string());
            if let Ok(target_date) = NaiveDate::parse_from_str(target_str, "%Y-%m-%d") {
                let days = (target_date - now.date_naive()).num_days();
                if days >= 0 {
                    lines.push(format!("{days} days remaining"));
                } else {
                    lines.push(format!("{} days ago", -days));
                }
            } else {
                lines.push(target_str.to_string());
            }
        }
        TileType::Progress => {
            let day_frac =
                (now.hour() as f32 * 3600.0 + now.minute() as f32 * 60.0 + now.second() as f32)
                    / 86400.0;
            let year_days = if is_leap(now.year()) { 366.0 } else { 365.0 };
            let year_frac = now.ordinal() as f32 / year_days;
            lines.push(format!(
                "Day  {} {:3.0}%",
                make_bar(day_frac, 14),
                day_frac * 100.0
            ));
            lines.push(format!(
                "Year {} {:3.0}%",
                make_bar(year_frac, 14),
                year_frac * 100.0
            ));
        }
        TileType::System => {
            let s = live.system;
            lines.push(format!(
                "CPU {} {:3.0}%",
                make_bar(s.cpu_pct / 100.0, 12),
                s.cpu_pct
            ));
            lines.push(format!(
                "RAM {} {:3.0}%",
                make_bar(s.ram_pct / 100.0, 12),
                s.ram_pct
            ));
            lines.push(format!(
                "DSK {} {:3.0}%",
                make_bar(s.disk_pct / 100.0, 12),
                s.disk_pct
            ));
            if s.on_battery || s.battery_pct > 0.0 {
                let flag = if s.charging { "+" } else { "" };
                lines.push(format!(
                    "BAT {} {:3.0}%{}",
                    make_bar(s.battery_pct / 100.0, 12),
                    s.battery_pct,
                    flag
                ));
            }
        }
        TileType::Notes => {
            let title = tile.get_str("title", "Notes");
            let width = tile.get_i64("width", 26).clamp(12, 48) as usize;
            lines.push(format!("-- {title} --"));
            let items = tile.get_str("items", "[x] Rust engine|[ ] Relax");
            for item in items.split('|').take(6) {
                let truncated: String = item.chars().take(width).collect();
                lines.push(truncated);
            }
        }
        TileType::Pomodoro => {
            let work_min = tile.get_i64("work", 25).max(1) as f32;
            let total = work_min * 60.0;
            let rem = (total - live.pomodoro.elapsed_sec).max(0.0);
            let mins = (rem / 60.0).floor() as u32;
            let secs = (rem % 60.0).floor() as u32;
            let state = if live.pomodoro.running {
                "FOCUS"
            } else {
                "PAUSED"
            };
            lines.push(format!("POMODORO [{state}]"));
            lines.push(format!("{mins:02}:{secs:02}"));
            let pct = (live.pomodoro.elapsed_sec / total).clamp(0.0, 1.0);
            lines.push(make_bar(pct, 16));
        }
        TileType::Worldclock => {
            let cities = tile.get_str("cities", "Tokyo|London|New York");
            let utc_hour = (now.hour() as i32 + 24 - now.offset().local_minus_utc() / 3600) % 24;
            for city in cities.split('|').take(5) {
                let name = city.trim();
                let offset = match name.to_ascii_lowercase().as_str() {
                    "tokyo" | "seoul" => 9,
                    "london" | "utc" => 0,
                    "new york" | "nyc" => -5,
                    "san francisco" | "la" => -8,
                    "berlin" | "paris" | "zurich" => 1,
                    "sydney" => 10,
                    "singapore" => 8,
                    _ => 0,
                };
                let hh = (utc_hour + offset + 24) % 24;
                lines.push(format!(
                    "{:<11} {:02}:{:02}",
                    truncate_str(name, 11),
                    hh,
                    now.minute()
                ));
            }
        }
        TileType::Nowplaying => {
            let title = if live.media.title.is_empty() {
                "Nothing playing"
            } else {
                &live.media.title
            };
            let artist = if live.media.artist.is_empty() {
                "Standby"
            } else {
                &live.media.artist
            };
            let icon = if live.media.playing { ">" } else { "||" };
            let width = tile.get_i64("width", 28).clamp(16, 48) as usize;
            lines.push(format!(
                "{icon} {}",
                truncate_str(title, width.saturating_sub(3))
            ));
            lines.push(truncate_str(artist, width).to_string());
            let pct = if live.media.duration_sec > 0.0 {
                live.media.position_sec / live.media.duration_sec
            } else {
                0.0
            };
            lines.push(make_bar(pct, width.saturating_sub(2).clamp(10, 24)));
        }
        TileType::Spectrum => {
            let bars = tile.get_i64("bars", 20).clamp(6, 40) as usize;
            let height = tile.get_i64("height", 5).clamp(3, 10) as usize;
            spectrum_bars = Some((bars, height));
        }
    }

    let pad_x = if tile.frame == "none" { 0 } else { 2 };
    let pad_y = if tile.frame == "none" { 0 } else { 1 };

    let (content_w, content_h) = if is_big_clock {
        (big_text_width(&big_text), BIG_TEXT_HEIGHT)
    } else if let Some((bars, height)) = spectrum_bars {
        (bars, height)
    } else {
        let w = lines.iter().map(|s| s.chars().count()).max().unwrap_or(4);
        (w, lines.len().max(1))
    };

    let box_w = (content_w + pad_x * 2).clamp(2, grid.cols.max(2));
    let box_h = (content_h + pad_y * 2).clamp(2, grid.rows.max(2));

    let cx = (tile.x.clamp(0.0, 1.0) * grid.cols as f32).round() as isize;
    let cy = (tile.y.clamp(0.0, 1.0) * grid.rows as f32).round() as isize;
    let x0 = (cx - box_w as isize / 2)
        .max(0)
        .min(grid.cols.saturating_sub(box_w) as isize) as usize;
    let y0 = (cy - box_h as isize / 2)
        .max(0)
        .min(grid.rows.saturating_sub(box_h) as isize) as usize;

    let fill_bg = if tile.frame == "none" {
        None
    } else {
        Some(grid.bg.shade(0.6))
    };
    grid.draw_box(x0, y0, box_w, box_h, &tile.frame, accent, fill_bg);

    let inner_x = x0 + pad_x;
    let inner_y = y0 + pad_y;

    if is_big_clock {
        draw_big_text(grid, inner_x, inner_y, &big_text, fg, b'#');
    } else if let Some((bars, height)) = spectrum_bars {
        for i in 0..bars {
            let band_idx = (i * 48) / bars.max(1);
            let val = if live.has_audio {
                live.audio_bands[band_idx.min(47)]
            } else {
                0.2 + 0.55 * (0.5 + 0.5 * (time * 3.2 + i as f32 * 0.45).sin())
            }
            .clamp(0.0, 1.0);
            let fill = (val * height as f32).round() as usize;
            for r in 0..height {
                let row = inner_y + height - 1 - r;
                if r < fill {
                    let frac = r as f32 / height.max(1) as f32;
                    let col = accent.lerp(fg, frac);
                    let ch = if r + 1 == fill { b'=' } else { b'#' };
                    grid.set(inner_x + i, row, ch, col);
                }
            }
        }
    } else {
        for (idx, line) in lines.iter().enumerate() {
            let ly = inner_y + idx;
            let lx = match tile.align.as_str() {
                "left" => inner_x,
                "right" => inner_x + content_w.saturating_sub(line.chars().count()),
                _ => inner_x + content_w.saturating_sub(line.chars().count()) / 2,
            };
            let line_color = if idx == 0 && lines.len() > 1 {
                accent.lerp(fg, 0.35)
            } else {
                fg
            };
            grid.put_str(lx, ly, line, line_color);
        }
    }

    let inv_c = 1.0 / grid.cols.max(1) as f32;
    let inv_r = 1.0 / grid.rows.max(1) as f32;
    TileBox {
        id: tile.id.clone(),
        x0: x0 as f32 * inv_c,
        y0: y0 as f32 * inv_r,
        x1: (x0 + box_w) as f32 * inv_c,
        y1: (y0 + box_h) as f32 * inv_r,
    }
}

fn make_bar(frac: f32, width: usize) -> String {
    let f = frac.clamp(0.0, 1.0);
    let filled = (f * width as f32).round() as usize;
    let mut s = String::with_capacity(width + 2);
    s.push('[');
    for i in 0..width {
        s.push(if i < filled { '#' } else { '-' });
    }
    s.push(']');
    s
}

fn truncate_str(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}
