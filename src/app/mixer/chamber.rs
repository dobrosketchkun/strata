use super::*;
use crate::world::World;

const SIZE: Cell = (130, 85);
const AREA: Rect = Rect::new(293., 180., 520., 340.);

fn tank(pack: Arc<Registry>, a: &str, b: &str, empty: bool) -> World {
    let mut w = World::with_materials(SIZE, 37, Default::default(), pack.clone());
    if !empty {
        let first = pack.get(a).unwrap();
        let second = pack.get(b).unwrap();
        // Put the lighter rising sample below its partner.
        let (top, bottom) = if pack.properties(first).phase == engine::materials::Phase::Gas {
            (second, first)
        } else {
            (first, second)
        };
        w.fill(7, 59, 116, 25, bottom);
        // Seed two converging pours at different heights. Stagger the rows
        // so grains can scatter on impact without a regular lattice of gaps.
        for side in [-1., 1.] {
            for row in 0..46 {
                let t = row as f32 / 45.;
                let y = 3. + t * 48. + side * 2.;
                let center = 65. + side * (43. - 22. * t);
                for col in -14..=14 {
                    let spread = 8. + 4. * t + 3. * w.rng.f32();
                    if (col as f32).abs() > spread || w.rng.f32() < 0.08 {
                        continue;
                    }
                    let x = center + col as f32 * 1.1 + w.rng.f32() * 0.5;
                    w.add(v(x, y), top);
                    let jitter = v(w.rng.f32() - 0.5, w.rng.f32() - 0.5);
                    w.p.last_mut().unwrap().vel = v(-side * 15., 20. + 14. * t) + jitter * 12.;
                }
            }
        }
    }
    w
}

pub(super) struct Chamber {
    world: World,
    canvas: Canvas,
    tex: Texture2D,
    clock: Clock,
    paused: bool,
    brush: usize,
    pouring: bool,
}
impl Chamber {
    pub fn new(pack: Arc<Registry>, a: &str, b: &str) -> Self {
        let canvas = Canvas::new(SIZE);
        let tex = canvas.texture();
        Self {
            world: tank(pack, a, b, false),
            canvas,
            tex,
            clock: Clock::default(),
            paused: false,
            brush: 0,
            pouring: false,
        }
    }
    pub fn restart(&mut self, pack: Arc<Registry>, a: &str, b: &str, empty: bool) {
        self.world = tank(pack, a, b, empty);
        self.clock = Clock::default();
    }
    pub fn draw(&mut self, m: V, d: &Draft, a: &str, b: &str, dialog: &mut Option<Dialog>) {
        frame(Rect::new(280., 76., 546., 666.));
        text("Mixing chamber", 293., 90., 22, LIGHT);
        let mut step = false;
        for (i, label) in [
            "Remix",
            if self.paused { "Run" } else { "Pause" },
            "Step",
            "Clear",
        ]
        .iter()
        .enumerate()
        {
            if button(
                Rect::new(489. + i as f32 * 82., 85., 78., 34.),
                label,
                i == 0,
                m,
            ) {
                match i {
                    0 | 3 => self.restart(d.pack().clone(), a, b, i == 3),
                    1 => self.paused = !self.paused,
                    _ => {
                        step = true;
                        self.paused = true
                    }
                }
            }
        }
        let (first, second) = (d.pack().get(a).unwrap(), d.pack().get(b).unwrap());
        for (i, kind) in [first, second].into_iter().enumerate() {
            let info = &d.pack().materials()[kind as usize];
            let x = 293. + i as f32 * 264.;
            let r = Rect::new(x, 130., 256., 38.);
            if face(r, self.brush == i, m) {
                self.brush = i;
                if i == 1 {
                    *dialog = Some(Dialog::Pick(Pick::Partner))
                }
            }
            panel(Rect::new(x + 11., 140., 18., 18.), info.color);
            text(if i == 0 { "A" } else { "B" }, x + 40., 139., 18, TEAL);
            fit(&info.name, Rect::new(x + 58., 130., 170., 38.), 18, LIGHT);
            if i == 1 {
                text(">", x + 232., 139., 18, DIM)
            }
        }
        tabs(
            m,
            Rect::new(293., 531., 520., 34.),
            &["Pour A", "Pour B", "Fire", "Blast", "Erase"],
            &mut self.brush,
        );
        let hover = AREA.contains(m);
        let p = (m - v(AREA.x, AREA.y)) / 4.;
        let right = is_mouse_button_down(MouseButton::Right);
        let brush = if right { 1 } else { self.brush };
        let r = if brush == 3 { 10. } else { 4.5 };
        if is_mouse_button_pressed(MouseButton::Left) {
            self.pouring = hover;
        }
        self.pouring &= is_mouse_button_down(MouseButton::Left);
        if hover && (right || self.pouring) {
            self.world.paint(
                p,
                r,
                [
                    Tool::Pour(first),
                    Tool::Pour(second),
                    Tool::Pour(fluid::Kind::Fire),
                    Tool::Blast,
                    Tool::Erase,
                ][brush],
            )
        }
        for _ in 0..self.clock.due(
            get_frame_time() as f64,
            self.paused || dialog.is_some(),
            step,
        ) {
            self.world.advance(None);
        }
        self.canvas.render(&self.world, (0, 0), (0, 0), None);
        self.canvas
            .draw(&self.tex, v(AREA.x, AREA.y), v(AREA.w, AREA.h));
        draw_rectangle_lines(AREA.x, AREA.y, AREA.w, AREA.h, 2., color(LINE));
        let caption = if hover {
            draw_circle_lines(m.x, m.y, 4. * r, 1.5, color(TEAL));
            let (name, _) = self.canvas.inspect_with(cell(p), d.pack());
            format!("{}    x {}   y {}", name, p.x as i32, p.y as i32)
        } else {
            "Right-click pours B".into()
        };
        text(&caption, 293., 578., 16, DIM);
        fit(
            &format!(
                "{} particles   {:.1} s",
                self.world.p.len(),
                self.world.tick as f32 / 60.
            ),
            Rect::new(580., 570., 233., 30.),
            16,
            TEAL,
        );
        panel(Rect::new(293., 606., 520., 1.), LINE);
        text("Composition", 293., 617., 18, LIGHT);
        let mut counts = vec![0usize; d.pack().materials().len()];
        for q in &self.world.p {
            counts[q.kind as usize] += 1
        }
        let mut rows = counts
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .collect::<Vec<_>>();
        rows.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        let mut x = 293.;
        for (i, (k, n)) in rows.iter().enumerate() {
            let info = &d.pack().materials()[*k];
            let width = 520. * **n as f32 / self.world.p.len() as f32;
            panel(Rect::new(x, 646., width, 6.), info.color);
            x += width;
            if i < 4 {
                let x = 293. + (i % 2) as f32 * 264.;
                let y = 669. + (i / 2) as f32 * 32.;
                panel(Rect::new(x, y, 14., 14.), info.color);
                text(&info.name, x + 24., y - 3., 17, LIGHT);
                fit(
                    &n.to_string(),
                    Rect::new(x + 181., y - 8., 67., 30.),
                    16,
                    DIM,
                );
            }
        }
        if rows.is_empty() {
            text("Pour a sample or click Remix.", 293., 670., 17, DIM)
        }
        if rows.len() > 4 {
            text(&format!("+ {} more", rows.len() - 4), 708., 617., 16, DIM)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_recipe_then_decay_uses_draft_for_new_ids() {
        let mut doc: Value = serde_json::from_str(engine::materials::DEFAULT_JSON).unwrap();
        doc["materials"].as_array_mut().unwrap().push(json!({"id":"FoamTest","name":"Foam","phase":"liquid","color":"bbccdd","mass":1,"drag":1,"lifetime":[0.1,0.1],"decay":"Gold"}));
        doc["reactions"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from":"Sand","near":"Water","into":"FoamTest"}));
        let pack = Arc::new(Registry::parse(&doc.to_string()).unwrap());
        let mut w = tank(pack.clone(), "Sand", "Water", true);
        let mut normal = World::new(SIZE, 37);
        for world in [&mut w, &mut normal] {
            world.add(v(20., 40.), fluid::Kind::Sand);
            world.add(v(21., 40.), fluid::Kind::Water);
            for _ in 0..4 {
                world.advance(None)
            }
        }
        assert_eq!(w.p[0].kind, pack.get("FoamTest").unwrap());
        assert!(engine::blueprint::Blueprint::scene(&w, None).is_err());
        assert_eq!(normal.p[0].kind, fluid::Kind::Sand);
        assert!(normal.materials().get("FoamTest").is_none());
        for _ in 0..10 {
            w.advance(None)
        }
        assert_eq!(w.p[0].kind, fluid::Kind::Gold);
        assert!(engine::blueprint::Blueprint::scene(&w, None).is_ok());
    }
    #[test]
    fn heat_uses_local_threshold_and_product() {
        let mut doc: Value = serde_json::from_str(engine::materials::DEFAULT_JSON).unwrap();
        doc["materials"].as_array_mut().unwrap().push(json!({"id":"Alloy","name":"Alloy","phase":"grain","color":"bbccdd","mass":1,"drag":1,"heated":{"after":0.01,"into":"Gold"}}));
        let pack = Arc::new(Registry::parse(&doc.to_string()).unwrap());
        let mut w = tank(pack.clone(), "Alloy", "Fire", true);
        w.add(v(20., 40.), pack.get("Alloy").unwrap());
        w.add(v(21., 40.), fluid::Kind::Fire);
        for _ in 0..4 {
            w.advance(None)
        }
        assert_eq!(w.p[0].kind, fluid::Kind::Gold);
    }
    #[test]
    fn opening_pair_reacts_in_tank() {
        let pack = Arc::new(Registry::parse(engine::materials::DEFAULT_JSON).unwrap());
        let mut w = tank(pack.clone(), "MoonDust", "Water", false);
        for _ in 0..60 {
            w.advance(None)
        }
        assert!(w.p.iter().any(|q| Some(q.kind) == pack.get("MoonInk")));
    }
}
