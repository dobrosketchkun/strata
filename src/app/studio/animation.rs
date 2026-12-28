use super::*;
use actors::{LABELS, MOTIONS};
const SYMBOLS: [u8; 6] = *b"bhsE#.";
pub(super) struct Stroke {
    rows: Vec<Vec<u8>>,
    last: Cell,
    ink: u8,
}
impl Stroke {
    fn line(&mut self, to: Cell) {
        let n = (self.last.0 - to.0)
            .abs()
            .max((self.last.1 - to.1).abs())
            .max(1);
        for i in 0..=n {
            let p = xy(self.last).lerp(xy(to), i as f32 / n as f32).round();
            self.rows[p.y as usize][p.x as usize] = self.ink;
        }
        self.last = to;
    }
}
fn pixel(c: u8, colors: [u32; 4]) -> u32 {
    match c {
        b'b' => colors[0],
        b'h' => colors[1],
        b's' => colors[2],
        b'E' | b'e' => colors[3],
        b'#' => 0x140f21,
        _ => 0x23374b,
    }
}
// Grids are ASCII by construction. Keep the top-left pixel fixed and add
// transparent cells to the right and bottom when enlarging a drawing.
fn resize(rows: &[Value], (width, height): Cell) -> Value {
    let mut out = Vec::new();
    for j in 0..height as usize {
        let mut row = rows.get(j).map_or("", name).to_owned();
        row.truncate(width as usize);
        row.push_str(&".".repeat(width as usize - row.len()));
        out.push(row);
    }
    json!(out)
}

#[test]
fn enlarging_and_trimming_preserves_the_original_pixels() {
    let rows = json!([".E#", "hsb"]);
    let big = resize(rows.as_array().unwrap(), (5, 3));
    assert_eq!(big, json!([".E#..", "hsb..", "....."]));
    assert_eq!(resize(big.as_array().unwrap(), (3, 2)), rows);
}
impl State {
    pub(super) fn pixels(
        &mut self,
        m: V,
        area: Rect,
        rows: &Value,
        colors: [u32; 4],
        ink: u8,
    ) -> Option<Value> {
        let rows = rows.as_array().unwrap();
        let size = (name(&rows[0]).len() as i32, rows.len() as i32);
        let (r, s) = board(area, size, 48.);
        let pos = v(r.x, r.y);
        let left = is_mouse_button_pressed(MouseButton::Left);
        let right = is_mouse_button_pressed(MouseButton::Right);
        let at = cell((m - pos) / s);
        let inside = point_in(m - pos, v(r.w, r.h));
        if inside && (left || right) {
            self.paint = Some(Stroke {
                rows: rows.iter().map(|r| name(r).as_bytes().to_vec()).collect(),
                last: at,
                ink: if right { b'.' } else { ink },
            });
        }
        if inside {
            if let Some(d) = &mut self.paint {
                d.line(at)
            }
        }
        panel(area, 0x0d1825);
        for (y, row) in rows.iter().enumerate() {
            let bytes = self
                .paint
                .as_ref()
                .map_or_else(|| name(row).as_bytes(), |d| d.rows[y].as_slice());
            for (x, &b) in bytes.iter().enumerate() {
                let col = if self.tab == 2 && b == b'#' {
                    0x71c1b8
                } else if b == b'.' && (x + y) % 2 == 0 {
                    0x1a2c40
                } else {
                    pixel(b, colors)
                };
                panel(Rect::new(r.x + x as f32 * s, r.y + y as f32 * s, s, s), col);
            }
        }
        paint_grid(r, s);
        let limit = if self.tab == 2 { (320, 180) } else { (32, 32) };
        let dx = cycle(
            m,
            Rect::new(550., 689., 125., 35.),
            &format!("W {}", size.0),
        );
        let dy = cycle(
            m,
            Rect::new(685., 689., 125., 35.),
            &format!("H {}", size.1),
        );
        let next = (
            (size.0 + dx).clamp(1, limit.0),
            (size.1 + dy).clamp(1, limit.1),
        );
        if next != size {
            self.paint = None;
            return Some(resize(rows, next));
        }
        if inside {
            draw_rectangle_lines(
                r.x + at.0 as f32 * s,
                r.y + at.1 as f32 * s,
                s,
                s,
                2.,
                color(TEAL),
            );
        }
        if !is_mouse_button_down(MouseButton::Left) && !is_mouse_button_down(MouseButton::Right) {
            return self.paint.take().map(|d| {
                json!(d
                    .rows
                    .into_iter()
                    .map(|r| String::from_utf8(r).unwrap())
                    .collect::<Vec<_>>())
            });
        }
        None
    }
    pub(super) fn animation(&mut self, m: V, p: &Pack, doc: &mut Value) {
        let def = &p.catalog.creatures[self.actor];
        let skin = format!("{:?}", def.skin);
        let a = &mut doc["creatures"][&skin];
        let old = self.motion;
        tabs(
            m,
            Rect::new(296., 92., 514., 36.),
            &LABELS,
            &mut self.motion,
        );
        if self.motion != old {
            self.frame = 0;
        }
        let key = LABELS[self.motion].to_lowercase();
        let clip = &a["animations"][&key];
        let len = clip.as_array().map_or(0, Vec::len);
        self.frame = self.frame.min(len.saturating_sub(1));
        let label = if len == 0 {
            "No clip".into()
        } else {
            format!("Frame {} / {len}", self.frame + 1)
        };
        let d = cycle(m, Rect::new(296., 144., 206., 34.), &label);
        if d != 0 {
            self.frame = step(self.frame, d, len);
            self.play = false
        }
        if button(
            Rect::new(511., 144., 143., 34.),
            if len == 0 { "New clip" } else { "Copy frame" },
            false,
            m,
        ) {
            if len == 0 {
                a["animations"][&key] = json!([{"ticks":8}]);
            } else {
                let frame = clip[self.frame].clone();
                self.frame += 1;
                a["animations"][&key]
                    .as_array_mut()
                    .unwrap()
                    .insert(self.frame, frame);
            }
            self.play = false;
            return;
        }
        if button(Rect::new(662., 144., 148., 34.), "Remove frame", false, m) && len > 0 {
            if len == 1 {
                a["animations"].as_object_mut().unwrap().remove(&key);
            } else {
                a["animations"][&key]
                    .as_array_mut()
                    .unwrap()
                    .remove(self.frame);
            }
            self.play = false;
            return;
        }
        let t = if self.play {
            (get_time() * 60.) as u32
        } else {
            clip.as_array()
                .into_iter()
                .flatten()
                .take(self.frame)
                .map(|v| int(&v["ticks"]) as u32)
                .sum()
        };
        actors::portrait(
            p,
            self.actor,
            Rect::new(RIGHT, 92., WIDTH, 176.),
            self.motion,
            t,
        );
        if button(
            Rect::new(RIGHT, 280., 116., 34.),
            if self.play { "Freeze" } else { "Play clip" },
            self.play,
            m,
        ) {
            self.play = !self.play;
            if !self.play && len > 0 {
                let frames = clip.as_array().unwrap();
                let mut at = t % frames.iter().map(|f| int(&f["ticks"]) as u32).sum::<u32>();
                for (i, f) in frames.iter().enumerate() {
                    let duration = int(&f["ticks"]) as u32;
                    if at < duration {
                        self.frame = i;
                        break;
                    }
                    at -= duration;
                }
            }
        }
        fit(
            &format!("{} skin    /    {:?}", skin, MOTIONS[self.motion]),
            Rect::new(RIGHT + 120., 280., 268., 34.),
            18,
            TEAL,
        );
        let mut f = clip[self.frame].clone();
        let original = f.clone();
        if len > 0 {
            let max_ticks = int(&f["ticks"]).max(120) as f64;
            self.stat(m, 334., "Ticks", &mut f, "ticks", (1., max_ticks, 1.));
            let mut off = pair(&f["offset"]);
            for (i, label) in ["Offset X", "Offset Y"].into_iter().enumerate() {
                let axis = if i == 0 { &mut off.0 } else { &mut off.1 };
                if let Some(n) = self.number(
                    m,
                    377. + 43. * i as f32,
                    label,
                    *axis as f64,
                    (-32., 32., 1.),
                ) {
                    *axis = int(&n);
                    f["offset"] = json!(off);
                }
            }
            let mut layers = vec![String::new()];
            if let Some(map) = a["layers"].as_object() {
                layers.extend(map.keys().cloned());
            }
            if let Some(l) = pick(
                m,
                Rect::new(RIGHT + 124., 463., 264., 33.),
                name(&f["layer"]),
                &layers,
            ) {
                actors::optional(&mut f, "layer", l)
            }
            text("Limb layer", RIGHT, 470., 17, DIM);
        } else {
            fit_hint("Add a clip to animate this pose. Missing clips use the idle animation or base sprite.",Rect::new(RIGHT,350.,WIDTH,90.));
        }
        let layer = name(&f["layer"]).to_owned();
        if len == 0 {
            self.plane = 0
        }
        tabs(
            m,
            Rect::new(296., 193., 514., 34.),
            &["Base sprite", "This frame", "Limb layer"],
            &mut self.plane,
        );
        if self.plane == 2 && layer.is_empty() || len == 0 {
            self.plane = 0
        }
        let colors = p.art.creatures[&def.skin].colors;
        let rows = match self.plane {
            1 if !f["sprite"].is_null() => &f["sprite"],
            2 => &a["layers"][&layer]["sprite"],
            _ => &a["sprite"],
        };
        if let Some(rows) = self.pixels(
            m,
            Rect::new(297., 240., 512., 350.),
            rows,
            colors,
            SYMBOLS[self.brush],
        ) {
            match self.plane {
                1 => f["sprite"] = rows,
                2 => a["layers"][&layer]["sprite"] = rows,
                _ => a["sprite"] = rows,
            }
            self.play = false;
        }
        for (i, s) in ["Base", "Light", "Shade", "Eye", "Line", "Erase"]
            .iter()
            .enumerate()
        {
            let r = Rect::new(296. + i as f32 * 86.5, 606., 80., 65.);
            if face(r, self.brush == i, m) {
                self.brush = i
            }
            panel(
                Rect::new(r.x + 12., r.y + 8., 56., 21.),
                pixel(SYMBOLS[i], colors),
            );
            fit(s, Rect::new(r.x, r.y + 32., 80., 29.), 16, LIGHT);
        }
        if self.plane == 1 && !f["sprite"].is_null() {
            if button(
                Rect::new(296., 689., 242., 35.),
                "Revert frame to base",
                false,
                m,
            ) {
                f.as_object_mut().unwrap().remove("sprite");
            }
        } else {
            fit(
                if self.plane == 2 {
                    "Shared limb layer"
                } else if self.plane == 1 {
                    "Paint to override the base"
                } else {
                    "Shared base sprite"
                },
                Rect::new(296., 689., 242., 35.),
                16,
                DIM,
            );
        }
        if f != original {
            a["animations"][&key][self.frame] = f;
            self.play = false;
        }
        text("Skin palette", RIGHT, 516., 20, LIGHT);
        for (i, label) in ["Base", "Light", "Shade", "Eye"].iter().enumerate() {
            let y = 552. + i as f32 * 43.;
            let r = Rect::new(RIGHT, y, WIDTH, 35.);
            let hex = name(&a["colors"][i]);
            if face(r, false, m) {
                self.ask(
                    "Skin color   /   Six RGB hex digits",
                    format!("/creatures/{skin}/colors/{i}"),
                    hex,
                )
            }
            panel(Rect::new(RIGHT + 8., y + 7., 44., 21.), colors[i]);
            text(label, RIGHT + 65., y + 7., 17, LIGHT);
            fit(hex, Rect::new(RIGHT + 230., y, 150., 35.), 17, TEAL);
        }
    }
}
