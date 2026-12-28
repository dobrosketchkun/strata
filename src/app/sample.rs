//! An isolated tabletop test in the Field kit. Never tick the paused mine.
use super::*;
use crate::{fluid::Kind, world::World};

const SIZE: Cell = (86, 46);
pub(super) struct Shelf {
    pub open: bool,
    focus: usize,
    sample: Option<Sample>,
}

struct Sample {
    kind: Kind,
    tank: World,
    clock: Clock,
    canvas: Canvas,
    texture: Texture2D,
}

fn tank(kind: Kind, test: Option<Kind>) -> World {
    let mut w = World::new(SIZE, 37);
    w.fill(23, 6, 40, 14, kind);
    if let Some(other) = test {
        w.fill(6, 34, 74, 11, other);
    }
    w
}

impl Shelf {
    pub fn new() -> Self {
        Self {
            open: arg("--pack") && !engine::materials::registry().extras().is_empty(),
            focus: 0,
            sample: None,
        }
    }
    pub fn draw(&mut self, m: V, tool: &mut usize, count: usize) -> bool {
        let pages = count.div_ceil(12);
        if pages > 1 {
            let page = self.focus / 12;
            if button(
                Rect::new(682., 214., 106., 33.),
                &format!("{} / {}    >", page + 1, pages),
                false,
                m,
            ) {
                self.focus = (page + 1) % pages * 12;
            }
        }
        let first = self.focus / 12 * 12;
        let n = (count - first).min(12);
        for j in 0..n {
            let r = Rect::new(
                132. + (j % 6) as f32 * 149.,
                255. + (j / 6) as f32 * 48.,
                141.,
                41.,
            );
            let index = BRUSH.len() + first + j;
            if r.contains(m) {
                self.focus = first + j;
            }
            if tool_button(r, index, *tool == index, m) {
                *tool = index;
                return true;
            }
        }
        let k = BRUSH.len() + self.focus;
        let Tool::Pour(kind) = brush(k) else {
            unreachable!()
        };
        let entry = kind.material();
        let props = engine::materials::registry().properties(kind);
        let y = 260. + n.div_ceil(6) as f32 * 48.;
        frame(Rect::new(132., y, 888., 536. - y));
        panel(Rect::new(132., y, 4., 536. - y), entry.color);
        text(&entry.name, 154., y + 15., 23, entry.color);
        let stats = format!(
            "{:?}      Mass {}      Drag {}",
            props.phase, props.mass, props.drag
        );
        fit(&stats, Rect::new(408., y + 11., 302., 33.), 17, DIM);
        for (i, line) in entry
            .recipes
            .iter()
            .take(if n > 6 { 3 } else { 5 })
            .enumerate()
        {
            text(line, 154., y + 54. + i as f32 * 23., 17, LIGHT);
        }

        if self.sample.as_ref().is_none_or(|s| s.kind != kind) {
            let canvas = Canvas::new(SIZE);
            self.sample = Some(Sample {
                kind,
                tank: tank(kind, None),
                clock: Clock::default(),
                texture: canvas.texture(),
                canvas,
            });
        }
        let sample = self.sample.as_mut().unwrap();
        text("Test with", 154., 490., 17, DIM);
        for (i, (label, contact)) in [
            ("Water", Some(Kind::Water)),
            ("Fire", Some(Kind::Fire)),
            ("Oil", Some(Kind::Oil)),
            ("Reset", None),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                Rect::new(247. + i as f32 * 116., 481., 109., 36.),
                label,
                false,
                m,
            ) {
                sample.tank = tank(kind, contact);
                sample.clock = Clock::default();
            }
        }
        for _ in 0..sample.clock.due(get_frame_time() as f64, false, false) {
            sample.tank.advance(None);
        }
        let top = ((536. + y - 138.) * 0.5).round();
        frame(Rect::new(736., top - 2., 262., 142.));
        sample.canvas.render(&sample.tank, (0, 0), (0, 0), None);
        sample
            .canvas
            .draw(&sample.texture, v(738., top), xy(SIZE) * 3.);
        fit(tool_hint(k), Rect::new(125., 548., 900., 34.), 18, LIGHT);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_tank_mixes_and_heats_materials() {
        let get = |id| engine::materials::registry().get(id).unwrap();
        for (input, other, product) in [
            ("MoonDust", Kind::Water, "MoonInk"),
            ("MoonInk", Kind::Fire, "DreamMist"),
            ("Wax", Kind::Fire, "WaxMelt"),
            ("WaxMelt", Kind::Water, "Wax"),
        ] {
            let mut w = tank(get(input), Some(other));
            crate::checks::run(&mut w, 100);
            assert!(
                w.p.iter().any(|q| q.kind == get(product)),
                "{input} -> {product}"
            );
        }
    }
}
