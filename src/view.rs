use crate::{
    fluid::{Kind::*, COLORS, NAMES},
    mine::{Mine, VIEW},
    world::World,
    *,
};
use macroquad::prelude::{
    draw_texture_ex, Color, DrawTextureParams, FilterMode, Image, Texture2D, WHITE,
};
pub fn color(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color::from_rgba(r, g, b, 255)
}
fn tint(rgb: u32, k: f32) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    u32::from_be_bytes([
        0,
        (r as f32 + k) as u8,
        (g as f32 + k) as u8,
        (b as f32 + k) as u8,
    ])
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let mut a = a.to_be_bytes();
    for (k, v) in a.iter_mut().zip(b.to_be_bytes()) {
        *k = (*k as f32 * (1. - t) + v as f32 * t) as u8
    }
    u32::from_be_bytes(a)
}
pub struct Canvas {
    w: i32,
    h: i32,
    pub rgb: Vec<u32>,
    ids: Vec<u8>,
    wet: Vec<bool>,
}
impl Canvas {
    pub fn new((w, h): Cell) -> Self {
        let n = (w * h) as usize;
        Self {
            w,
            h,
            rgb: vec![0; n],
            ids: vec![0; n],
            wet: vec![false; n],
        }
    }
    pub fn inspect(&self, (x, y): Cell) -> (&'static str, u32) {
        let i = (x + self.w * y) as usize;
        let name = match self.ids[i] {
            0 => "Air",
            ROCK => "Stone",
            WOOD => "Timber",
            ORE => "Ore",
            LAMP => "Lamp",
            WALL => "Inert wall",
            6 => "Splinters",
            7 => "Rubble",
            8 => "Miner",
            28 => "Freight crate",
            29 => "Impact keg",
            30 => "Armed keg",
            31 => "Counterweight",
            32 => "Chain ? 1 hit left",
            33 => "Chain ? 2 hits left",
            34 => "Chain ? 3 hits left",
            id => NAMES[(id - 9) as usize],
        };
        (name, self.rgb[i])
    }
    fn index(&self, (x, y): Cell) -> Option<usize> {
        (x >= 0 && x < self.w && y >= 0 && y < self.h).then_some((y * self.w + x) as usize)
    }
    fn put(&mut self, c: Cell, col: u32, m: u8) {
        if let Some(i) = self.index(c) {
            self.rgb[i] = col;
            self.ids[i] = m
        }
    }
    fn line(&mut self, p: V, q: V, col: u32, id: u8) {
        let n = p.distance(q).ceil().max(1.) as i32;
        for i in 0..=n {
            let c = cell(p.lerp(q, i as f32 / n as f32).round());
            if id == 0 {
                if let Some(k) = self.index(c) {
                    self.rgb[k] = col
                }
            } else {
                self.put(c, col, id)
            }
        }
    }
    fn glow(&mut self, p: V, r: i32, col: u32, strength: f32) {
        let (x, y) = cell(p);
        for j in (y - r).max(0)..=(y + r).min(self.h - 1) {
            for i in (x - r).max(0)..=(x + r).min(self.w - 1) {
                let k = (1. - ((i - x).pow(2) + (j - y).pow(2)) as f32 / (r * r) as f32)
                    .max(0.)
                    .powi(3)
                    * strength;
                let n = (j * self.w + i) as usize;
                let mut c = self.rgb[n].to_be_bytes();
                for (a, b) in c.iter_mut().zip(col.to_be_bytes()) {
                    *a = a.saturating_add((b as f32 * k) as u8)
                }
                self.rgb[n] = u32::from_be_bytes(c)
            }
        }
    }
    pub fn background(seed: u32) -> Self {
        let mut bg = Self::new((640, 360));
        let mut rng = fastrand::Rng::with_seed(seed as u64);
        for y in 0..360 {
            for x in 0..640 {
                let f = x as f32;
                let t = y as f32;
                let light = 0.46
                    + 0.21 * (f * 0.05).sin()
                    + 0.2 * (f * 0.032 + t * 0.04).sin()
                    + 0.28 * ((f - t * 0.18) * 0.064).cos().max(0.).powi(5);
                bg.put((x, y), blend(0x08111f, 0x184655, light), 0)
            }
        }
        for (d, c) in [0x142f3d, 0x102431, 0x0d1c29].into_iter().enumerate() {
            for i in (0..640).step_by(87 + d * 40) {
                let w = rng.i32(8..27);
                for j in 0..360 {
                    let k = i + (5. * (j as f32 * 0.06).sin()) as i32 + rng.i32(-2..3);
                    for x in k..k + w + rng.i32(-3..3) {
                        bg.put((x, j), c, 0)
                    }
                }
            }
        }
        for j in (0..360).step_by(65) {
            for i in (-10..640).step_by(113) {
                let c = 0x0c1924;
                let p = xy((i, j + rng.i32(0..39)));
                let mut line = |a, b| bg.line(p + xy(a), p + xy(b), c, 0);
                for a in [4, 54] {
                    for u in 0..3 {
                        line((a + u, -28), (a + u, 46));
                        line((0, u), (83, u))
                    }
                    line((a, 23), (a + 26, 0));
                    line((a + 26, 23), (a, 0))
                }
                line((5, -24), (23, -18));
                line((23, -18), (38, -17));
                line((38, -17), (55, -24));
                let hub = p + v(56., -19.);
                for k in 0..48 {
                    let a = k as f32 * std::f32::consts::TAU / 48.;
                    let d = V::from_angle(a);
                    bg.line(hub + d * 7., hub + d * 8., c, 0);
                    if k % 6 == 0 {
                        bg.line(hub, hub + d * 7., c, 0)
                    }
                }
                bg.put(cell(p + v(24., -16.)), 0xc17f41, 0)
            }
        }
        bg
    }
    pub fn render(&mut self, w: &World, offset: Cell, origin: Cell, bg: Option<&Canvas>) {
        let (ox, oy) = offset;
        let x0 = ox + origin.0;
        let y0 = oy + origin.1;
        let width = self.w as usize;
        self.ids.fill(0);
        self.wet.fill(false);
        for y in 0..self.h {
            for x in 0..self.w {
                let k = (x + self.w * y) as usize;
                self.rgb[k] = if let Some(bg) = bg {
                    let a = (x + (x0 as f32 * 0.47).floor() as i32).rem_euclid(bg.w);
                    let b = (y + (y0 as f32 * 0.47).floor() as i32).rem_euclid(bg.h);
                    bg.rgb[(a + bg.w * b) as usize]
                } else if x % 10 == 0 && y % 10 == 0 {
                    0x2d4055
                } else {
                    0x131c2a
                }
            }
        }
        let mut fires = vec![];
        for q in &w.p {
            if q.kind == Water {
                if let Some(k) = self.index(cell(q.p - xy(offset))) {
                    self.wet[k] = true
                }
            }
        }
        for k in width + 1..self.rgb.len() - width - 1 {
            if k % width != 0
                && k % width != width - 1
                && ((self.wet[k - 1] && self.wet[k + 1])
                    || (self.wet[k - width] && self.wet[k + width]))
            {
                self.rgb[k] = if w.mine { 0x13739e } else { 0x2781cf };
                self.ids[k] = 9
            }
        }
        for pass in 0..3 {
            for (i, q) in w.p.iter().enumerate() {
                let m = q.kind;
                if pass
                    != match m {
                        Gas | Steam | Smoke => 0,
                        Sand => 2,
                        _ => 1,
                    }
                {
                    continue;
                }
                let p = q.p - xy(offset);
                let Some(k) = self.index(cell(p)) else {
                    continue;
                };
                let mut c = match q.tag {
                    1 => 0xc07a43,
                    2 => 0x84767a,
                    _ => COLORS[m as usize],
                };
                if m == Water && w.mine {
                    c = if k >= width && !self.wet[k - width] {
                        0x67e0e6
                    } else {
                        0x1989b3
                    }
                }
                if m == Oil {
                    c += ((q.exposure * 210.).min(65.) as u32) << 16
                }
                if matches!(m, Fire | Burning) {
                    fires.push(p);
                    c = 0xff0038 + ((95 + (q.life * 260.) as u32 % 139) << 8)
                }
                c = tint(c, ((i * 17) % 29) as f32 - 14.);
                if pass == 0 {
                    c = blend(
                        self.rgb[k],
                        c,
                        if m == Smoke {
                            0.8 * (q.life / 5.).clamp(0., 1.)
                        } else {
                            0.75
                        },
                    )
                }
                if m == Sand
                    && q.tag == 0
                    && (self.wet[k]
                        || solids::DIR
                            .iter()
                            .any(|&d| self.index(cell(p + xy(d))).is_some_and(|j| self.wet[j])))
                {
                    c = blend(c, 0x284567, 0.2)
                }
                self.rgb[k] = c;
                self.ids[k] = match q.tag {
                    1 => 6,
                    2 => 7,
                    _ => 9 + m as u8,
                }
            }
        }
        let mut lamps = vec![];
        for j in 0..self.h {
            for i in 0..self.w {
                let (x, y) = (i + ox, j + oy);
                let m = w.at((x, y));
                if m == AIR {
                    continue;
                }
                let above = w.at((x, y - 1)) == AIR;
                let below = w.at((x, y + 1)) == AIR;
                let side = w.at((x - 1, y)) == AIR || w.at((x + 1, y)) == AIR;
                let wx = x0 + i;
                let wy = y0 + j;
                let mut c = surface(
                    m,
                    (wx, wy),
                    above,
                    below,
                    side,
                    w.at((x, y - 3)) == WOOD && w.at((x, y + 3)) == WOOD,
                    w.mine,
                );
                if m == LAMP && w.at((x - 1, y)) != LAMP && w.at((x, y - 1)) != LAMP {
                    lamps.push(v(i as f32 + 1., j as f32 + 1.))
                }
                if timber(m) {
                    if let Some(&heat) = w.heat.get(&(x / 4, y / 4)) {
                        c = blend(c, 0xf54217, heat.min(1.))
                    }
                }
                self.put((i, j), c, m)
            }
        }
        for (&h, piece) in &w.rigid.parts {
            let s = w.rigid.pose(h);
            let pos = s.pos - xy(offset);
            if let Some(prop) = piece.prop {
                if let Some(c) = prop.chain() {
                    let a = c.anchor - xy(offset) - V::splat(0.5);
                    let b = pos + s.rotate(props::HOOK) - V::splat(0.5);
                    let steel = match c.links {
                        1 => 0xff633d,
                        2 => 0xffad4d,
                        _ => 0xa0c5ce,
                    };
                    let count = (a.distance(b) / 5.).round().max(1.) as i32;
                    let side = (b - a).normalize_or_zero().perp();
                    let step = (b - a) / count as f32;
                    self.line(a, b, 0x233240, prop.id());
                    for i in 0..count {
                        let p = a + step * i as f32;
                        let q = p + step * 0.6;
                        self.line(p - side, p + side, steel, prop.id());
                        self.line(p - side, q - side, steel, prop.id());
                        self.line(p + side, q + side, 0x527081, prop.id());
                        self.line(q - side, q + side, 0x779299, prop.id());
                        self.line(q, p + step, steel, prop.id());
                    }
                    self.line(a - V::X * 2., a + V::X * 2., 0xd89649, prop.id());
                }
                if prop.armed() {
                    self.glow(pos, 13, 0xff5419, 0.55 + (w.tick as f32 * 0.5).sin() * 0.25);
                }
            }
            let radius = (piece.max - piece.min).length();
            let (xmin, ymin) = cell(pos - V::splat(radius));
            let (xmax, ymax) = cell(pos + V::splat(radius));
            let axis = V::from_angle(-s.angle);
            for y in ymin.max(0)..=ymax.min(self.h - 1) {
                for x in xmin.max(0)..=xmax.min(self.w - 1) {
                    let local = cell(axis.rotate(center((x, y)) - pos) + piece.origin);
                    if piece.cells.contains(&local) {
                        if let Some(prop) = piece.prop {
                            self.put((x, y), prop.color(local, w.tick), prop.id());
                            continue;
                        }
                        let (a, b) = local;
                        let m = if piece.stone { ROCK } else { WOOD };
                        let col = surface(
                            m,
                            local,
                            !piece.cells.contains(&(a, b - 1)),
                            !piece.cells.contains(&(a, b + 1)),
                            false,
                            piece.cells.contains(&(a, b + 3)),
                            w.mine,
                        );
                        self.put((x, y), col, m)
                    }
                }
            }
        }
        if w.mine {
            for p in lamps {
                self.glow(
                    p,
                    17 + (w.tick as f32 * 0.16 + p.x).sin().round() as i32,
                    0x5a310a,
                    1.,
                )
            }
            for &p in fires.iter().step_by((fires.len() / 12).max(1)) {
                self.glow(p, 9, 0x401503, 1.)
            }
        }
    }
    pub fn diver(&mut self, g: &Mine, aim: V) {
        let pos = g.pos - g.viewport();
        let (x, y) = cell(pos.round());
        let aim = aim - g.viewport();
        let d = if aim.x >= pos.x { 1 } else { -1 };
        let t = g.world.tick;
        self.glow(pos - v(0., 7.), 20, 0x27220c, 1.);
        for &(p, _, born) in &g.world.blasts {
            let p = p + g.origin - g.viewport();
            let age = (t - born) as f32;
            self.glow(p, 22, 0xdc963c, (1. - age / 13.).max(0.));
            if age < 4. {
                self.line(pos - v(0., 5.), p, 0xffea92, 0)
            }
            for i in 0..48 {
                let n = V::from_angle(i as f32 * std::f32::consts::TAU / 48.);
                if age < 8. {
                    let r = 4. + age * 1.6;
                    self.line(p + n * r, p + n * (r + 1.), 0xffbc4a, 0)
                }
                if i < 19 && i as f32 >= age {
                    let delta = V::from_angle(i as f32 * 2.391)
                        * ((age + 2.) * (0.43 + (i % 5) as f32 * 0.19));
                    let q = p + delta + v(0., 0.026 * age * age);
                    self.line(q, q + delta * 0.15, 0xffb94f, 0)
                }
            }
        }
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (x + y * self.w) as usize;
                let amount = 0.40 * ((x as f32 / 96. - 1.).powi(4) + (y as f32 / 54. - 1.).powi(4));
                self.rgb[i] = blend(self.rgb[i], 0, amount)
            }
        }
        let mut rect = |a, b, w, h, c| {
            for u in a..a + w {
                for z in b..b + h {
                    self.put((x + u * d, y + z), c, 8)
                }
            }
        };
        let ink = 0x151425;
        for i in 0..9 {
            rect(
                -3 - i,
                -7 + (t as f32 * 0.15 - i as f32 * 0.66).sin().round() as i32,
                1,
                2,
                0xed4d3c,
            )
        }
        if g.thrust && !g.grounded {
            for i in 0..6 {
                rect(
                    -3 + (t as i32 + i) % 2,
                    -2 + i,
                    1,
                    1,
                    if i < 3 { 0x7ffbf4 } else { 0x248ead },
                )
            }
        }
        for a in [-2i32, 1] {
            let dy = if g.grounded {
                (g.walk * 0.68).sin().round() as i32 * a.signum()
            } else {
                0
            };
            rect(a, -3, 2, 3 + dy, ink);
            rect(a, -1 + dy, 3, 1, 0xab684a)
        }
        for (a, b, w, h, c) in [
            (-4, -7, 3, 5, ink),
            (-4, -6, 2, 3, 0x46bbb9),
            (-3, -7, 6, 5, ink),
            (-2, -6, 4, 3, 0x286475),
            (-3, -11, 7, 5, ink),
            (-2, -12, 5, 1, ink),
            (-2, -11, 5, 4, 0xec9431),
            (-1, -11, 4, 1, 0xffdf77),
            (0, -10, 4, 3, ink),
            (1, -10, 2, 2, 0x83fff2),
            (-3, -7, 6, 1, 0xfa5945),
        ] {
            rect(a, b, w, h, c)
        }
        let p = pos - v(0., 5.);
        let q = p + (aim - p).normalize_or_zero() * 8.;
        for i in [-1., 1.] {
            self.line(p + V::Y * i, q + V::Y * i, ink, 8)
        }
        self.line(p, q, 0xa69585, 8);
        self.put(cell(q), 0xffdf77, 8);
        if let Some((direction, born, hit)) = g.boot {
            let age = (t - born) as f32;
            if age < 13. {
                let hip = pos - v(0., 3.);
                let toe = hip + direction * (2. + 9. * (age * std::f32::consts::PI / 13.).sin());
                self.line(hip, toe, ink, 8);
                self.line(hip + V::Y, toe + V::Y, 0x338591, 8);
                self.line(toe - direction, toe + direction * 2., 0xffbe68, 8);
                if hit && age < 8. {
                    for i in -2..=2 {
                        let d = V::from_angle(i as f32 * 0.55).rotate(direction);
                        let spark = hip + direction * 10. + age * d;
                        self.line(spark, spark + d, 0xffe782, 0)
                    }
                }
            }
        }
    }
    pub fn image(&self) -> Image {
        let mut image = Image::gen_image_color(self.w as u16, self.h as u16, WHITE);
        for (pixel, &rgb) in image.bytes.as_chunks_mut::<4>().0.iter_mut().zip(&self.rgb) {
            pixel.copy_from_slice(&((rgb << 8) | 255).to_be_bytes())
        }
        image
    }
    pub fn export(&self, path: &str) {
        // Macroquad expects framebuffer row order for PNG export.
        let mut img = self.image();
        let stride = self.w as usize * 4;
        for y in 0..self.h as usize / 2 {
            let (a, b) = img.bytes.split_at_mut((self.h as usize - y - 1) * stride);
            a[y * stride..(y + 1) * stride].swap_with_slice(&mut b[..stride]);
        }
        img.export_png(path)
    }
    pub fn texture(&self) -> Texture2D {
        let tex = Texture2D::from_image(&self.image());
        tex.set_filter(FilterMode::Nearest);
        tex
    }
    pub fn draw(&self, tex: &Texture2D, p: V, size: V) {
        tex.update(&self.image());
        draw_texture_ex(
            tex,
            p.x,
            p.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                ..Default::default()
            },
        )
    }
}
fn surface(
    m: u8,
    (x, y): Cell,
    above: bool,
    below: bool,
    side: bool,
    vertical: bool,
    mine: bool,
) -> u32 {
    let n = ((x as i64 * 17 + y as i64 * 41 + (x as i64 % 61) * (y as i64 % 61) * 7).rem_euclid(13)
        - 6) as f32;
    let a = x as f32;
    let b = y as f32;
    match m {
        LAMP => 0xffcf52,
        ORE => tint(0xcc7834, n * 5.),
        WALL => {
            if (x + y).rem_euclid(8) < 3 {
                0x3f7681
            } else {
                0x647fb5
            }
        }
        WOOD => {
            if above {
                0xdb974d
            } else if below {
                0x532c24
            } else if x % 8 == 0 && y % 3 == 1 {
                0x3d2928
            } else {
                tint(
                    if mine { 0x753f28 } else { 0x95552b },
                    n + ((if vertical { x } else { y }).rem_euclid(11) * 7 % 11) as f32 * 3.,
                )
            }
        }
        _ if above && mine => tint(if n > 0. { 0x94b078 } else { 0x5d8573 }, n * 2.),
        _ => tint(
            if mine { 0x2c2b3c } else { 0x516276 },
            n + 10. * (b * 0.78 + a * 0.17 + (a * 0.17).sin() * 1.8).sin()
                + 6. * (a * 0.18 + b * 0.24).sin()
                + if side || below || above { 19. } else { 0. },
        ),
    }
}
pub fn mine_frame(g: &Mine, canvas: &mut Canvas, bg: &Canvas, aim: V) {
    debug_assert_eq!((canvas.w, canvas.h), VIEW);
    canvas.render(
        &g.world,
        cell(g.viewport() - g.origin),
        cell(g.origin),
        Some(bg),
    );
    canvas.diver(g, aim)
}
