use super::*;

pub(super) struct Painter {
    brush: usize,
    page: usize,
    lift: bool,
    start: Option<Cell>,
}
impl Default for Painter {
    fn default() -> Self {
        Self {
            brush: 1,
            page: 0,
            lift: false,
            start: None,
        }
    }
}
fn area(at: Cell, size: Cell) -> Rect {
    Rect::new(
        94. + (at.0 + 72) as f32 * 5.,
        84. + (at.1 + 66) as f32 * 5.,
        size.0 as f32 * 5.,
        size.1 as f32 * 5.,
    )
}
fn outline(r: Rect, ink: u32) {
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., color(ink))
}
impl Atlas {
    pub(super) fn painter(&mut self, m: V) -> Result<(), String> {
        let board = area((-72, -66), (145, 133));
        frame(Rect::new(20., 76., 873., 678.));
        panel(board, 0x0c1621);
        for (i, ink) in [(0, 0x203444), (1, 0x36505b)] {
            for x in (-70i32..=70).step_by(10) {
                if (x == 0) as usize == i {
                    let r = area((x, -66), (1, 133));
                    panel(Rect::new(r.x, r.y, 1., r.h), ink);
                }
            }
            for y in (-60i32..=60).step_by(10) {
                if (y == 0) as usize == i {
                    let r = area((-72, y), (145, 1));
                    panel(Rect::new(r.x, r.y, r.w, 1.), ink);
                    let label = y.to_string();
                    fit(&label, Rect::new(33., r.y - 12., 50., 24.), 15, DIM);
                }
            }
        }
        let mut palette = vec![
            ("air", "Air", 0x29465a),
            ("wood", "Wood", 0xcb8443),
            ("rock", "Rock", 0x77849d),
            ("lamp", "Lamp", 0xffcf52),
            ("wall", "Wall", 0x688add),
            ("ore", "Solid ore", 0xca6744),
        ];
        palette.extend(
            engine::materials::registry()
                .materials()
                .iter()
                .map(|a| (a.id.as_str(), a.name.as_str(), a.color)),
        );
        let (paint, label, ink) = palette[self.paint.brush];
        let p = cell((m - v(board.x, board.y)) / 5.);
        let p = (p.0 - 72, p.1 - 66);
        let inside = point_in(m - v(board.x, board.y), v(board.w, board.h));
        let hover = self.d.top(p);
        for b in self.d.brushes() {
            let r = area(b.at, b.size);
            panel(r, pigment(b));
            if b.tile == WOOD {
                for k in (0..b.size.1).step_by(2) {
                    panel(Rect::new(r.x, r.y + k as f32 * 5., r.w, 1.), 0x9a6131);
                }
            }
        }
        for x in -72..=72 {
            let r = area((x, -66), (1, 133));
            draw_line(r.x, r.y, r.x, r.bottom(), 1., color(DARK).with_alpha(0.24))
        }
        for y in -66..=66 {
            let r = area((-72, y), (145, 1));
            draw_line(r.x, r.y, r.right(), r.y, 1., color(DARK).with_alpha(0.24))
        }
        outline(board, LINE);
        outline(area((0, 0), (1, 1)), TEAL);
        if inside && is_mouse_button_pressed(MouseButton::Right) {
            if let Some(i) = hover {
                let id = self.d.doc()["structures"][&self.d.sel().stamp][i]["paint"]
                    .as_str()
                    .unwrap();
                self.paint.brush = palette.iter().position(|v| v.0 == id).unwrap();
                self.paint.page = self.paint.brush / 33;
                self.paint.lift = false;
            }
        }
        if self.paint.lift {
            if let Some(i) = hover {
                let b = &self.d.brushes()[i];
                outline(area(b.at, b.size), AMBER);
                if inside && is_mouse_button_pressed(MouseButton::Left) {
                    self.d.lift(p)?;
                }
            }
        } else {
            if inside && is_mouse_button_pressed(MouseButton::Left) {
                self.paint.start = Some(p)
            }
            if let Some(a) = self.paint.start {
                let end = (p.0.clamp(-72, 72), p.1.clamp(-66, 66));
                let at = (a.0.min(end.0), a.1.min(end.1));
                let size = ((a.0 - end.0).abs() + 1, (a.1 - end.1).abs() + 1);
                let r = area(at, size);
                draw_rectangle(r.x, r.y, r.w, r.h, color(ink).with_alpha(0.8));
                outline(r, LIGHT);
                fit(
                    &format!("{} x {}", size.0, size.1),
                    Rect::new(820., 374., 72., 30.),
                    16,
                    TEAL,
                );
                if !is_mouse_button_down(MouseButton::Left) {
                    self.paint.start = None;
                    if inside {
                        self.d.paint(a, p, paint)?;
                    }
                }
            } else if inside {
                outline(area(p, (1, 1)), LIGHT);
            }
        }
        frame(Rect::new(909., 76., 351., 678.));
        self.templates(m, Rect::new(922., 90., 325., 36.));
        if glyph(m, Rect::new(922., 136., 158., 32.), "New template", false) {
            self.ask(
                "structures",
                format!("Building{}", keys(&self.d.doc()["structures"]).len() + 1),
            )
        }
        if glyph(m, Rect::new(1088., 136., 159., 32.), "Duplicate", false) {
            self.ask(
                "duplicate",
                format!("Copy{}", keys(&self.d.doc()["structures"]).len() + 1),
            )
        }
        let count = self.d.brushes().len();
        let suffix = if inside {
            format!("X {}   Y {}", p.0, p.1)
        } else {
            "145 x 133 cells".into()
        };
        fit(
            &format!("{count} / 128 shapes      {suffix}"),
            Rect::new(922., 175., 325., 30.),
            16,
            DIM,
        );
        if glyph(
            m,
            Rect::new(922., 214., 158., 34.),
            "Draw rectangle",
            !self.paint.lift,
        ) {
            self.paint.lift = false
        }
        if glyph(
            m,
            Rect::new(1088., 214., 159., 34.),
            "Lift rectangle",
            self.paint.lift,
        ) {
            self.paint.lift = true
        }
        let pages = palette.len().div_ceil(33);
        let delta = cycle(
            m,
            Rect::new(922., 260., 325., 32.),
            &format!("{}     {} / {}", label, self.paint.page + 1, pages),
        );
        self.paint.page = step(self.paint.page, delta, pages);
        for (i, (_, name, c)) in palette
            .iter()
            .enumerate()
            .skip(self.paint.page * 33)
            .take(33)
        {
            let r = Rect::new(
                922. + (i % 3) as f32 * 110.,
                303. + (i % 33 / 3) as f32 * 30.,
                105.,
                26.,
            );
            if face(r, self.paint.brush == i && !self.paint.lift, m) {
                self.paint.brush = i;
                self.paint.lift = false;
            }
            panel(Rect::new(r.x + 8., r.y + 8., 10., 10.), *c);
            fit(name, Rect::new(r.x + 20., r.y, 84., 26.), 14, LIGHT);
        }
        fit(
            if self.paint.lift {
                "Click a shape to reveal the layer below."
            } else {
                "Drag to paint. Right-click to sample."
            },
            Rect::new(919., 636., 330., 27.),
            16,
            DIM,
        );
        fit(
            "Air clears terrain. Unpainted cells keep it.",
            Rect::new(919., 662., 330., 25.),
            15,
            DIM,
        );
        if button(Rect::new(922., 697., 325., 42.), "Back to world", true, m) {
            self.painting = false;
            self.mode = Mode::Building;
            self.notice.clear();
        }
        Ok(())
    }
}
