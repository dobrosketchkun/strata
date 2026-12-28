use super::*;
use crate::{
    monsters::Wildlife,
    terrain::{generate_with, CH, CW},
    world::World,
};
use rayon::prelude::*;

pub(super) const VIEWPORT: Rect = Rect::new(20., 126., 888., 492.);
pub(super) struct Preview {
    pub seed: u32,
    pub scale: i32,
    pub center: V,
    pub grid: bool,
    pub marks: bool,
    revision: u64,
    focus: String,
    rendered: Option<(Cell, i32, u32)>,
    bg: Option<Canvas>,
    canvas: Option<Canvas>,
    tex: Option<Texture2D>,
    pan: Option<(V, V)>,
}
pub(in crate::app) fn render(
    map: &worldgen::Map,
    seed: u32,
    corner: Cell,
    size: Cell,
    bg: &Canvas,
) -> Canvas {
    let x0 = (corner.0 - 1).div_euclid(CW);
    let y0 = (corner.1 - 1).div_euclid(CH);
    let nx = (corner.0 + size.0).div_euclid(CW) - x0 + 1;
    let ny = (corner.1 + size.1).div_euclid(CH) - y0 + 1;
    let origin = (x0 * CW, y0 * CH);
    let offset = (corner.0 - origin.0, corner.1 - origin.1);
    let pages: Vec<_> = (0..nx * ny)
        .into_par_iter()
        .map(|i| {
            let key = (x0 + i % nx, y0 + i / nx);
            (key, generate_with(map, seed, key))
        })
        .collect();
    let mut world = World::new((nx * CW, ny * CH), seed as u64);
    let mut wildlife = Wildlife::default();
    for (key, page) in pages {
        let (x, y) = ((key.0 - x0) * CW, (key.1 - y0) * CH);
        for j in 0..CH {
            let dst = (x + (y + j) * nx * CW) as usize;
            world.cells[dst..dst + CW as usize]
                .copy_from_slice(&page.cells[(j * CW) as usize..((j + 1) * CW) as usize]);
        }
        let delta = xy((x, y));
        wildlife.populate_with(map, seed, key, &page, delta);
        props::populate_with(map, seed, key, &page, delta, &mut world);
        for mut particle in page.p {
            particle.p += delta;
            world.p.push(particle);
        }
    }
    let mut canvas = Canvas::new(size);
    canvas.draft(&world, offset, origin, bg, map);
    for monster in &wildlife.mobs {
        canvas.creature(monster, cell(monster.pos - xy(offset)));
    }
    canvas
}
impl Preview {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            scale: 2,
            center: V::ZERO,
            grid: false,
            marks: true,
            revision: 0,
            focus: String::new(),
            bg: None,
            rendered: None,
            canvas: None,
            tex: None,
            pan: None,
        }
    }
    pub fn home(&mut self, d: &Draft) {
        self.center = d.selected().site - v(0., 16.);
        self.pan = None;
    }
    pub fn sync(&mut self, d: &Draft) {
        let size = (
            VIEWPORT.w as i32 / self.scale,
            VIEWPORT.h as i32 / self.scale,
        );
        let focus = format!(
            "{}/{}/{}",
            d.sel().layout,
            d.sel().biome,
            d.selected().site.y
        );
        if focus != self.focus {
            self.home(d);
            self.focus = focus;
        }
        let corner = cell(self.center - xy(size) * 0.5);
        let key = (corner, self.scale, self.seed);
        if self.rendered == Some(key) && self.revision == d.revision {
            return;
        }
        if self.rendered.is_none_or(|s| s.2 != self.seed) {
            self.bg = Some(Canvas::background(self.seed));
        }
        let canvas = render(&d.map, self.seed, corner, size, self.bg.as_ref().unwrap());
        self.tex = Some(canvas.texture());
        self.canvas = Some(canvas);
        self.revision = d.revision;
        self.rendered = Some(key);
    }
    pub fn draw(
        &mut self,
        d: &mut Draft,
        m: V,
        mode: Mode,
        creature: &str,
    ) -> Result<Option<V>, String> {
        self.sync(d);
        let r = VIEWPORT;
        let pos = v(r.x, r.y);
        let (corner, scale, _) = self.rendered.unwrap();
        let scale = scale as f32;
        let cell_at = cell((m - pos) / scale);
        let at = xy(corner) + xy(cell_at);
        let screen = |p: V| pos + (p - xy(corner)) * scale;
        let inside = point_in(m - pos, v(r.w, r.h));
        let site = d.selected().site;
        let over = inside.then(|| self.canvas.as_ref().unwrap().inspect(cell_at));
        draw_texture_ex(
            self.tex.as_ref().unwrap(),
            r.x,
            r.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(v(r.w, r.h)),
                ..Default::default()
            },
        );
        if self.grid {
            let line = color(0x96e8eb).with_alpha(0.38);
            for x in (corner.0..corner.0 + r.w as i32 / scale as i32).filter(|x| x % CW == 0) {
                let p = screen(v(x as f32, 0.)).x;
                draw_line(p, r.y, p, r.bottom(), 1., line);
            }
            for y in (corner.1..corner.1 + r.h as i32 / scale as i32).filter(|y| y % CH == 0) {
                let p = screen(v(0., y as f32)).y;
                draw_line(r.x, p, r.right(), p, 1., line);
            }
        }
        let mut nearest = None;
        let mut best = 14.;
        let mut marker = |p: V, ink: u32, what: &'static str, i: usize| {
            let q = screen(p) + V::splat(scale * 0.5);
            if !r.contains(q) {
                return;
            }
            let dist = q.distance(m);
            if dist < best && what != "site" {
                best = dist;
                nearest = Some((what, i));
            }
            let ink = if dist < 14. { 0xffffff } else { ink };
            if what == "site" {
                draw_line(q.x, q.y, q.x, q.y - 22., 2., color(TEAL));
                draw_triangle(
                    q - v(0., 22.),
                    q - v(0., 13.),
                    q + v(12., -18.),
                    color(TEAL),
                );
            } else {
                draw_circle_lines(q.x, q.y, 9., 2., color(DARK));
                draw_circle_lines(q.x, q.y, 8., 1.5, color(ink));
                draw_circle(q.x, q.y, 2., color(ink));
            }
        };
        if self.marks || mode != Mode::Pan {
            marker(site, TEAL, "site", 0);
            for (i, &(_, off)) in d.selected().landmarks.iter().enumerate() {
                marker(site + xy(off), AMBER, "landmarks", i)
            }
            for (i, &(_, off)) in d.selected().encounters.iter().enumerate() {
                marker(site + xy(off), 0xff87a0, "encounters", i)
            }
        }
        if inside && is_mouse_button_pressed(MouseButton::Left) && mode == Mode::Pan {
            self.pan = Some((m, self.center));
        }
        if let Some((start, old)) = self.pan {
            if is_mouse_button_down(MouseButton::Left) {
                self.center = (old - (m - start) / scale)
                    .round()
                    .clamp(V::splat(-1_000_000.), V::splat(1_000_000.));
            } else {
                self.pan = None;
            }
        }
        if inside && mouse_wheel().1 != 0. {
            let next = (self.scale + mouse_wheel().1.signum() as i32).clamp(1, 4);
            self.center = at - (m - r.center()) / next as f32;
            self.scale = next;
        }
        let mut label = if let Some((name, ink)) = over {
            panel(Rect::new(36., 631., 12., 12.), ink);
            format!("{}    X {}    Y {}", name, at.x, at.y)
        } else {
            format!(
                "{}    /    {} cells below surface",
                d.selected().name,
                (site.y as i32) - d.map.ground
            )
        };
        let mut start = None;
        if inside && mode == Mode::PickStart {
            let p = screen(at - v(2., 10.));
            draw_rectangle_lines(p.x, p.y, 5. * scale, 10. * scale, 2., color(TEAL));
            if is_mouse_button_pressed(MouseButton::Left) {
                start = Some(at);
            }
        } else if inside {
            if let Some((group, i)) = nearest {
                label = format!(
                    "{}    /    Right-click to remove",
                    d.definition()[group][i][0].as_str().unwrap()
                );
                if is_mouse_button_pressed(MouseButton::Right) {
                    d.remove(group, i)?;
                }
            }
            if mode != Mode::Pan {
                let p = cell(at - site);
                if mode == Mode::Building {
                    for b in d.brushes() {
                        let a = screen(at + xy(b.at)).max(pos);
                        let z = screen(at + xy(b.at) + xy(b.size)).min(pos + v(r.w, r.h));
                        if z.x > a.x && z.y > a.y {
                            draw_rectangle(
                                a.x,
                                a.y,
                                z.x - a.x,
                                z.y - a.y,
                                color(pigment(b)).with_alpha(0.66),
                            );
                        }
                    }
                }
                draw_circle_lines(m.x, m.y, 8., 2., color(TEAL));
                if is_mouse_button_pressed(MouseButton::Left) {
                    if mode == Mode::Building {
                        d.place("landmarks", &d.sel().stamp.clone(), p)?;
                    } else {
                        d.place("encounters", creature, p)?;
                    }
                }
            }
        }
        text(&label, 57., 627., 16, LIGHT);
        text(
            &format!(
                "View    X {}    Y {}",
                self.center.x.round(),
                self.center.y.round()
            ),
            672.,
            627.,
            16,
            DIM,
        );
        Ok(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_uses_the_unsaved_map_and_real_particles() {
        let root = tempfile::tempdir().unwrap();
        let mut draft = Draft::open(root.path(), Some("amber")).unwrap();
        draft.select_stamp("still".into());
        let bg = Canvas::background(37);
        let sample = |d: &Draft| {
            let c = render(&d.map, 37, (40, 456), (80, 60), &bg);
            c.inspect((19, 12)).0
        };
        assert_eq!(sample(&draft), "Resin");
        draft.paint((0, 0), (1, 1), "Water").unwrap();
        assert_eq!(sample(&draft), "Water");
        draft.history(false).unwrap();
        assert_eq!(sample(&draft), "Resin");
        assert!(!root.path().join("world.json").exists());
    }
}
