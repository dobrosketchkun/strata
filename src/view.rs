use crate::props::PropArt;
use crate::{
    fluid::{Kind::*, COLORS, NAMES},
    mine::Mine,
    regions::{Region, Region::*},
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
// Keep particle kinds in their own range, separate from prop and actor IDs.
const PARTICLE_ID: u8 = 64;
pub struct Canvas {
    w: i32,
    h: i32,
    pub rgb: Vec<u32>,
    ids: Vec<u8>,
    wet: Vec<bool>,
    rock: Vec<(Cell, u32)>,
    vignette: Vec<u32>,
    backdrops: Vec<Vec<u32>>,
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
            rock: Vec::new(),
            vignette: Vec::new(),
            backdrops: Vec::new(),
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
            32 => "Chain - 1 hit left",
            33 => "Chain - 2 hits left",
            34 => "Chain - 3 hits left",
            35..=42 => monsters::NAMES[(self.ids[i] - 35) as usize],
            43 => "Cinder bolt",
            44 => "Etchant glob",
            45 => "Frost shard",
            46 => "Burning oil glob",
            47 => "Impact link",
            48 => "Impact switch",
            id => NAMES[(id - PARTICLE_ID) as usize],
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
        for region in [Pines, Rime, Bloom, Caldera] {
            let mut layer = Self::new((640, 360));
            for x in 0..640 {
                let t = x as f32 * std::f32::consts::TAU / 640.;
                let peak =
                    158. + 27. * (t * 4.).sin() + 16. * (t * 9.).cos() + 6. * (t * 23.).sin();
                let ridge = 179. + 18. * (t * 3.).sin() + 9. * (t * 11.).cos();
                for y in 0..360 {
                    let z = y as f32;
                    let mottled = (0.45
                        + 0.22 * (t * 7. + z * 0.022).cos()
                        + 0.2 * (t * 17. - z * 0.05).sin())
                    .clamp(0., 1.);
                    let c = match region {
                        Pines => {
                            let sun = (v(x as f32, z) - v(205., 112.)).length();
                            if z >= ridge + 26. {
                                0x234b50
                            } else if z >= ridge {
                                0x3c6866
                            } else if z >= peak {
                                if z < peak + 5. + 7. * (t * 35.).sin() {
                                    0xd1e5d8
                                } else {
                                    0x6c959c
                                }
                            } else if sun < 13. {
                                0xfff4b8
                            } else {
                                let sky = blend(0x326b9c, 0xffd69c, (z / 176.).clamp(0., 1.));
                                blend(sky, 0xffecae, (1. - sun / 52.).max(0.).powi(2))
                            }
                        }
                        Rime => blend(0x07142e, 0x245274, mottled),
                        Bloom => blend(0x100e26, 0x33335c, mottled),
                        Caldera => blend(0x1e0d1d, 0x6a241e, mottled),
                        _ => unreachable!(),
                    };
                    layer.put((x, y), c, 0)
                }
            }
            for _ in 0..80 {
                let x = rng.i32(0..640);
                let y = rng.i32(0..360);
                let h = rng.i32(16..58);
                match region {
                    Pines => {
                        let base = 207. + 19. * (x as f32 * 0.029).sin();
                        for i in 0..h {
                            let span = (h - i) / 7 + i % 7 / 3;
                            for a in -span..=span {
                                layer.put((x + a, base as i32 - i), 0x275356, 0)
                            }
                        }
                        if y < 128 {
                            for j in 0..3 {
                                let r = rng.i32(5..24);
                                for a in -r..r {
                                    layer.put((x + a, y + j), 0xe4caba, 0)
                                }
                            }
                        }
                    }
                    Rime => {
                        for j in 0..h * 2 {
                            let span = (h * 2 - j) / 9;
                            for a in -span..=span {
                                layer.put(
                                    (x + a + j / 6, y + j),
                                    if a <= 0 { 0x122946 } else { 0x193755 },
                                    0,
                                )
                            }
                        }
                    }
                    Bloom => {
                        for j in 0..h {
                            let u = x + (3. * (j as f32 / 13.).sin()) as i32;
                            layer.put((u, y + j), 0x191933, 0);
                            layer.put((u + 1, y + j), 0x191933, 0);
                            if j % 13 == 0 {
                                layer.put((u + 2, y + j), 0x528083, 0)
                            }
                        }
                        for a in -h / 3..=h / 3 {
                            let cap = ((h * h / 9 - a * a) as f32).sqrt() as i32 / 2;
                            for j in 0..cap {
                                layer.put((x + a, y - j), 0x211834, 0)
                            }
                        }
                    }
                    Caldera => {
                        for i in 0..h / 3 {
                            for j in i / 3..h + i / 3 {
                                layer.put((x + i, y + j), 0x30121e, 0)
                            }
                        }
                        layer.put((x, y), 0xf96e38, 0);
                        layer.glow(xy((x, y)), 6, 0x6c2815, 0.8);
                    }
                    _ => unreachable!(),
                }
            }
            bg.backdrops.push(layer.rgb);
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
        if let Some(bg) = bg {
            let a = ((x0 as f32 * 0.47).floor() as i32).rem_euclid(bg.w) as usize;
            let b = (y0 as f32 * 0.47).floor() as i32;
            for (y, row) in self.rgb.chunks_mut(width).enumerate() {
                let region = Region::at(y0 + y as i32);
                let which = match region {
                    Pines => 0,
                    Rime => 1,
                    Bloom => 2,
                    Caldera => 3,
                    Sump => 4,
                };
                let sy = if region == Pines {
                    (b + y as i32 + 401).clamp(0, bg.h - 1)
                } else {
                    (b + y as i32).rem_euclid(bg.h)
                };
                let start = sy as usize * bg.w as usize;
                let source =
                    &bg.backdrops.get(which).unwrap_or(&bg.rgb)[start..start + bg.w as usize];
                let mut col = a;
                let mut dest = &mut *row;
                while !dest.is_empty() {
                    let len = dest.len().min(source.len() - col);
                    dest[..len].copy_from_slice(&source[col..col + len]);
                    dest = &mut dest[len..];
                    col = 0;
                }
                // Fade the distant scenery as the camera passes a layer edge.
                let wy = y0 + y as i32;
                let next = Region::at(wy + 32);
                if next != region && bg.backdrops.len() == 4 {
                    let boundary = match region {
                        Pines => regions::GROUND + 75,
                        Sump => 260,
                        _ => wy + 380 - (wy - 260).rem_euclid(380),
                    };
                    let t = 1. - (boundary - wy) as f32 / 32.;
                    let layer = match next {
                        Rime => &bg.backdrops[1],
                        Bloom => &bg.backdrops[2],
                        Caldera => &bg.backdrops[3],
                        _ => &bg.rgb,
                    };
                    let start = (b + y as i32).rem_euclid(bg.h) as usize * bg.w as usize;
                    for (x, c) in row.iter_mut().enumerate() {
                        *c = blend(*c, layer[start + (x + a) % bg.w as usize], t)
                    }
                }
            }
        } else {
            for y in 0..self.h {
                for x in 0..self.w {
                    let k = (x + self.w * y) as usize;
                    self.rgb[k] = if x % 10 == 0 && y % 10 == 0 {
                        0x2d4055
                    } else {
                        0x131c2a
                    }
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
                && !self.wet[k]
                && ((self.wet[k - 1] && self.wet[k + 1])
                    || (self.wet[k - width] && self.wet[k + width])
                    || (self.wet[k - width - 1]
                        && self.wet[k - width + 1]
                        && self.wet[k + width - 1]
                        && self.wet[k + width + 1]))
            {
                self.rgb[k] = if bg.is_some() {
                    0x13739e
                } else {
                    tint(COLORS[Water as usize], ((k * 17) % 29) as f32 - 14.)
                };
                self.ids[k] = PARTICLE_ID + Water as u8
            }
        }
        for pass in 0..3 {
            for (i, q) in w.p.iter().enumerate() {
                let m = q.kind;
                if pass
                    != match m {
                        Gas | Steam | Smoke => 0,
                        Sand | Meat => 2,
                        _ => 1,
                    }
                {
                    continue;
                }
                let p = q.p - xy(offset);
                let Some(k) = self.index(cell(p)) else {
                    continue;
                };
                let mut c = match (m, q.tag) {
                    (Sand, 1) => 0xc07a43,
                    (Sand, 2) => 0x84767a,
                    (Blood, species) => monsters::TISSUE_COLORS[species as usize].0,
                    (Meat, species) => blend(
                        monsters::TISSUE_COLORS[species as usize].1,
                        0x452020,
                        (q.exposure / 1.4).min(1.),
                    ),
                    _ => COLORS[m as usize],
                };
                if m == Water && bg.is_some() {
                    c = if k >= width && !self.wet[k - width] {
                        0x67e0e6
                    } else {
                        0x1989b3
                    }
                }
                if m == Oil {
                    c += ((q.exposure * 210.).min(65.) as u32) << 16
                }
                if m == Lava && i % 21 == 0 {
                    self.glow(p, 13, 0x521400, 0.7)
                }
                if m == Glow && i % 6 == 0 {
                    self.glow(p, 10, 0x593609, 0.65)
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
                self.ids[k] = match (m, q.tag) {
                    (Sand, 1) => 6,
                    (Sand, 2) => 7,
                    _ => PARTICLE_ID + m as u8,
                }
            }
        }
        let mut lamps = vec![];
        // Cache only interior stone. Exposed edges, lights, damage and
        // temperature still update every frame. World keys survive scrolling.
        if bg.is_some() && self.rock.is_empty() {
            self.rock.resize(self.rgb.len(), ((i32::MIN, i32::MIN), 0));
        }
        let first = x0.rem_euclid(self.w);
        for j in 0..self.h {
            let line = (y0 + j).rem_euclid(self.h) * self.w;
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
                if bg.is_some() && m == ROCK && !above && !below && !side {
                    let col = first + i;
                    let k = line + if col >= self.w { col - self.w } else { col };
                    let entry = &mut self.rock[k as usize];
                    if entry.0 != (wx, wy) {
                        *entry = (
                            (wx, wy),
                            surface(ROCK, (wx, wy), false, false, false, false, true),
                        );
                    }
                    let index = (j * self.w + i) as usize;
                    self.rgb[index] = entry.1;
                    self.ids[index] = ROCK;
                    continue;
                }
                let mut c = surface(
                    m,
                    (wx, wy),
                    above,
                    below,
                    side,
                    w.at((x, y - 3)) == WOOD && w.at((x, y + 3)) == WOOD,
                    bg.is_some(),
                );
                if m == WOOD
                    && Region::at(wy) == Pines
                    && bg.is_some()
                    && !(178..226).contains(&wx)
                    && (w.at((x - 5, y)) == WOOD || w.at((x + 5, y)) == WOOD)
                {
                    c = tint(
                        if above { 0x7daa54 } else { 0x255536 },
                        ((wx * 7 + wy * 13).rem_euclid(27) - 13) as f32,
                    );
                }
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
        // Signal wires are drawn behind both bodies, independently of map order.
        for (&h, source) in &w.rigid.parts {
            let Some(target) = source.target.and_then(|id| w.rigid.handle(id)) else {
                continue;
            };
            let b = &w.rigid.parts[&target];
            let Some(axle) = b.pivot else { continue };
            let pose = w.rigid.pose(target);
            let a = w.rigid.pose(h).pos - xy(offset);
            let end = pose.pos + pose.rotate(center(axle) - b.origin) - xy(offset);
            let steps = a.distance(end).ceil().max(1.) as i32;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let p = a.lerp(end, t) + V::Y * 32. * t * (1. - t);
                let (x, y) = cell(p);
                self.put((x, y + 1), 0x553521, 47);
                self.put((x, y), if i % 7 < 3 { 0xffdc89 } else { 0xbf7136 }, 47);
            }
        }
        for (&h, piece) in &w.rigid.parts {
            let linked = piece
                .target
                .and_then(|id| w.rigid.handle(id))
                .is_some_and(|target| w.rigid.parts[&target].pivot.is_some());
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
                        if linked && !piece.cells.contains(&(a, b - 1)) {
                            self.put(
                                (x, y),
                                if a.rem_euclid(6) < 3 {
                                    0xffcd58
                                } else {
                                    0x4c3431
                                },
                                48,
                            );
                            continue;
                        }
                        if let Some((cx, cy)) = piece.pivot {
                            let d2 = (cx - a).pow(2) + (cy - b).pow(2);
                            if d2 <= 20 {
                                let brass = match d2 {
                                    0..=2 if linked => 0x6effd0,
                                    0..=2 => 0x263340,
                                    3..=6 => 0xa36330,
                                    7..=12 => 0xffcf70,
                                    _ => 0x543624,
                                };
                                self.put((x, y), brass, m);
                                continue;
                            }
                        }
                        let col = surface(
                            m,
                            local,
                            !piece.cells.contains(&(a, b - 1)),
                            !piece.cells.contains(&(a, b + 1)),
                            false,
                            piece.cells.contains(&(a, b + 3)),
                            bg.is_some(),
                        );
                        self.put((x, y), col, m)
                    }
                }
            }
        }
        if bg.is_some() {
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
    fn wildlife(&mut self, g: &Mine) {
        use crate::monsters::Species::*;
        let offset = g.viewport() - g.origin;
        for m in &g.wildlife.mobs {
            let pos = m.pos - offset;
            if !point_in(pos + V::splat(20.), xy((self.w, self.h)) + V::splat(40.)) {
                continue;
            }
            let (x, y) = cell(pos);
            let id = 35 + m.kind as u8;
            let (base, bright, shadow, eye) = match m.kind {
                Tick => (0xb04151, 0xff7961, 0x63203a, 0xffed92),
                Ox => (0x855752, 0xcc8968, 0x453043, 0xff492b),
                Wing => (0x974fb5, 0xf995d8, 0x522766, 0x98ffdf),
                Eye => (0xcd432c, 0xff992b, 0x76253e, 0xfff097),
                Spitter => (0x489749, 0xb1d72f, 0x1e5550, 0xf6fa8c),
                Wisp => (0x2abce4, 0xbcfaff, 0x20619d, 0xffffff),
                Puff => (0xce4f98, 0xffb6cf, 0x652b62, 0xfffa8b),
                Drake => (0xe45126, 0xffb52b, 0x6a2234, 0xfffb83),
            };
            let glow = if m.windup > 0 {
                1.
            } else if m.kind == Eye {
                0.45
            } else {
                0.12
            };
            self.glow(pos, 13, bright, glow);
            let pulse = m.windup > 0 && m.windup % 8 < 4;
            let bob = (m.phase * 1.4).sin().round() as i32;
            let step = (m.phase * 3.).sin().round() as i32;
            let flap = ((m.phase * 3.5).sin() * 3.).round() as i32;
            let ink = 0x140f21;
            let d = m.facing as i32;
            let mut dot = |a: i32, b: i32, col| {
                self.put(
                    (x + d * a, y + b),
                    if m.flash > 3 {
                        0xfffbe7
                    } else if pulse && col == eye {
                        0xffffff
                    } else {
                        col
                    },
                    id,
                )
            };
            let sprite: &[&str] = match m.kind {
                Wisp => &[
                    "...hh...", "..#hh#..", ".#hbbh#.", "#bbEEbb#", "#sbEEbs#", ".#sbbs#.",
                    "..#ss#..", "...h#...",
                ],
                Puff => &[
                    "...####...",
                    "..#hbbh#..",
                    ".#bbhhbb#.",
                    "#hbbbbbbh#",
                    "#bbsbsbsb#",
                    ".##ssss##.",
                    "..#hEEh#..",
                    "..#bbbs#..",
                    "..#s##s#..",
                    "..##..##..",
                ],
                Drake => &[
                    "......h...h.....",
                    "....h#b#.#b#..h.",
                    "...#bbbh#bbb##b#",
                    "..#hbbbbbbhbEEb#",
                    "##bbbbssbbbsbbb#",
                    "bsbbssbbssb####.",
                    "#sssbbsbbsshbb#.",
                    "..##ss##ss####..",
                    "...#b#..#b#.....",
                    "...###..###.....",
                ],
                Tick => &[".####.", "#bbhh#", "#sbbEe", "#ss#h#"],
                Ox => &[
                    "...#####.........",
                    "..#hhhhh##..#..#.",
                    ".#bhhbbbb###h##h#",
                    "#hbbsbbbhbbbhbbh#",
                    "#bbssbbbbbbsbssb#",
                    "#bsssbbsbbb#EE#b#",
                    "#sssssbssbbsssb##",
                    ".#sssss##ssbbbhh#",
                    "..##ss#..#ss###.#",
                    "....##....##.....",
                ],
                Wing => &[
                    "..###...", "..#hb##.", ".#bhbbh#", "#ssb#EE#", ".#ssbb#.", "..###h..",
                ],
                Eye => &[
                    "..#...#...",
                    "..b###b...",
                    ".#bhhhh#..",
                    "#bhs##sh#.",
                    "#bs#EEE#b#",
                    "#bs#E#E#b#",
                    "#bs#EEE#b#",
                    ".#bs##sb#.",
                    "..#bbbb#..",
                    "...####...",
                ],
                Spitter => &[
                    "..######...",
                    ".#hbhhbh#..",
                    "#hbbbbbbh#.",
                    "#bsshhssb##",
                    ".#s#EE#sbEh",
                    "..#ssssbb##",
                    "..#sbsbs#..",
                    ".##s###s##.",
                ],
            };
            let crouch = if m.windup > 0 && matches!(m.kind, Tick | Ox | Puff | Drake) {
                1
            } else {
                0
            };
            match m.kind {
                Wisp => {
                    for i in 0..4 {
                        let p =
                            V::from_angle(m.phase + i as f32 * std::f32::consts::FRAC_PI_2) * 6.;
                        dot(p.x.round() as i32, p.y.round() as i32, bright);
                    }
                }
                Puff => {
                    for i in [-3, 0, 3] {
                        dot(i, -6 + bob, eye)
                    }
                }
                Drake => {
                    for i in 0..5 {
                        dot(-8 - i, bob - i / 2, if i == 4 { bright } else { base })
                    }
                    dot(-4 + step, 4, bright);
                    dot(1 - step, 4, bright);
                }
                Wing => {
                    for side in [-1, 1] {
                        for i in 2..=8 {
                            let z = if m.dash > 0 { 2 } else { (flap * i) / 6 - 2 };
                            dot(side * i, z - 1, bright);
                            dot(side * i, z, base);
                            if i % 3 != 0 {
                                dot(side * i, z + 1, shadow)
                            }
                        }
                    }
                }
                Eye => {
                    for i in [-3, 0, 3] {
                        for j in 0..4 {
                            dot(
                                i + ((m.phase * 2. + j as f32 * 0.9).sin() * 1.5) as i32,
                                4 + j,
                                if j == 3 { bright } else { shadow },
                            )
                        }
                    }
                }
                Ox => {
                    for i in [-6, -3, 2, 5] {
                        let k = if m.vel.x.abs() > 3. {
                            if i % 2 == 0 {
                                step
                            } else {
                                -step
                            }
                        } else {
                            0
                        };
                        for j in 2..5 {
                            dot(i + k, j, base);
                            dot(i + k - 1, j, shadow)
                        }
                        dot(i + k, 5, ink);
                        dot(i + k + 1, 5, ink)
                    }
                }
                Tick => {
                    for i in [-1, 1] {
                        dot(i * 3, 0, shadow);
                        dot(i * 4, 1 - step.max(0), bright);
                        dot(i * 2, 1, ink)
                    }
                }
                Spitter => {
                    for i in [-3, 0, 3] {
                        dot(i, -4 + bob, bright);
                        dot(i + 1, -5 + bob, eye)
                    }
                }
            }
            for (j, row) in sprite.iter().enumerate() {
                for (i, b) in row.bytes().enumerate() {
                    let color = match b {
                        b'#' => ink,
                        b'b' => base,
                        b'h' => bright,
                        b's' => shadow,
                        b'E' | b'e' => eye,
                        _ => continue,
                    };
                    dot(
                        i as i32 - row.len() as i32 / 2,
                        j as i32 - m.kind.half().y as i32 + crouch,
                        color,
                    );
                }
            }
            if m.windup > 0 {
                let a = pos + m.aim * (m.kind.half().x + 1.);
                if matches!(m.kind, Eye | Spitter | Wisp | Drake) {
                    self.glow(a, 7, eye, 0.9);
                    for i in 0..4 {
                        let p = a + V::from_angle(i as f32 * 1.57 + m.phase * 2.)
                            * (1. + m.windup as f32 * 0.12);
                        self.put(cell(p), eye, id)
                    }
                } else {
                    self.line(a, a + m.aim * 4., 0xff5241, id);
                    self.put(cell(a + m.aim * 6.), 0xffeba4, id);
                }
            }
            if m.hp < m.kind.health() {
                let width = 2 * m.kind.half().x as i32;
                let top = y - m.kind.half().y as i32 - 4;
                for i in 0..width {
                    if let Some(k) = self.index((x - width / 2 + i, top)) {
                        self.rgb[k] = if i * m.kind.health() < width * m.hp {
                            0xff6352
                        } else {
                            0x310e24
                        }
                    }
                }
            }
        }
        for s in &g.wildlife.shots {
            let p = s.pos - offset;
            let (col, id) = match s.material {
                Etch => (0x9afa37, 44),
                Frost => (0x70ebff, 45),
                Burning => (0xffba32, 46),
                _ => (0xff6627, 43),
            };
            self.line(p - s.vel.normalize_or_zero() * 4., p, col, id);
            self.glow(p, 8, col, 0.85);
            self.put(cell(p), 0xfffee2, id);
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
        if self.vignette.is_empty() {
            for y in 0..self.h {
                for x in 0..self.w {
                    let amount = 0.40
                        * ((2. * x as f32 / self.w as f32 - 1.).powi(4)
                            + (2. * y as f32 / self.h as f32 - 1.).powi(4));
                    self.vignette.push(((1. - amount) * 256.).round() as u32);
                }
            }
        }
        for (c, &k) in self.rgb.iter_mut().zip(&self.vignette) {
            // Shade red and blue together in separate 16-bit lanes.
            let rb = ((*c & 0xff00ff) * k) >> 8;
            let green = ((*c & 0xff00) * k) >> 8;
            *c = (rb & 0xff00ff) | (green & 0xff00);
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
    let region = if mine { Region::at(y) } else { Sump };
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
        WOOD if region == Bloom => tint(
            if vertical {
                0x4d886e
            } else if above {
                0x78f8b3
            } else {
                0x93437e
            },
            n * 3.,
        ),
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
        _ if above && mine => tint(
            match region {
                Rime => 0xa3eeff,
                Bloom => 0x62dd98,
                Caldera => 0xf1854e,
                Pines => 0xa1cf51,
                Sump => {
                    if n > 0. {
                        0x94b078
                    } else {
                        0x5d8573
                    }
                }
            },
            n * 2.,
        ),
        _ => tint(
            if mine {
                match region {
                    Sump => 0x2c2b3c,
                    Pines => 0x5c4234,
                    Rime => 0x36638b,
                    Bloom => 0x402749,
                    Caldera => 0x41232a,
                }
            } else {
                0x516276
            },
            n + 10. * (b * 0.78 + a * 0.17 + (a * 0.17).sin() * 1.8).sin()
                + 6. * (a * 0.18 + b * 0.24).sin()
                + if side || below || above { 19. } else { 0. },
        ),
    }
}
pub fn mine_frame(g: &Mine, canvas: &mut Canvas, bg: &Canvas, aim: V) {
    debug_assert_eq!((canvas.w, canvas.h), g.zoom.size());
    canvas.render(
        &g.world,
        cell(g.viewport() - g.origin),
        cell(g.origin),
        Some(bg),
    );
    canvas.wildlife(g);
    canvas.diver(g, aim);
    if g.hurt_flash > 0 {
        for pixel in &mut canvas.rgb {
            *pixel = blend(*pixel, 0xe5283c, g.hurt_flash as f32 * 0.018)
        }
    }
}
