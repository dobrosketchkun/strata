use crate::{
    fluid::{
        Kind::{self, *},
        Particle,
    },
    worldgen::{Biome, Brush, Map, Structure},
    *,
};
pub const CW: i32 = 80;
pub const CH: i32 = 60;
pub const AREA: usize = (CW * CH) as usize;
pub struct Page {
    pub cells: Vec<u8>,
    pub p: Vec<Particle>,
}
pub(crate) fn noise(seed: u32, x: f64, y: f64, sx: f64, sy: f64) -> f64 {
    let x = x / sx;
    let y = y / sy;
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    let hash = |a: i64, b: i64| {
        let h = (a * 374761393 + b * 668265263 + seed as i64 * 1274126177) as u32;
        let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        (h ^ (h >> 16)) as f64 / 2147483648. - 1.
    };
    let smooth = |t: f64| t * t * (3. - 2. * t);
    let (u, w) = (smooth(x - x.floor()), smooth(y - y.floor()));
    let row = |b| hash(i, b) * (1. - u) + hash(i + 1, b) * u;
    row(j) * (1. - w) + row(j + 1) * w
}
fn caves(biome: &Biome, seed: u32, x: f64, y: f64) -> (u8, Option<Kind>) {
    let n = |k, s, t| noise(seed.wrapping_add(k), x, y, s, t);
    let dx = n(1, 74., 97.);
    let dy = n(2, 96., 65.);
    let grain = n(3, 9., 7.);
    let rough = n(4, 3., 3.);
    let (u, v) = (x + 32. * dx + 5. * grain, y + 28. * dy + 4. * grain);
    let edge = grain * 0.08 + rough * 0.04;
    let [sx, sy] = biome.scale;
    let f = noise(seed.wrapping_add(5), u, v, sx, sy);
    let m = noise(seed.wrapping_add(6), u, v, 145., 116.);
    let h = y - 68. - 69. * noise(seed.wrapping_add(7), x, 0., 119., 1.) - 16. * dy;
    let l = x - 179. - 88. * noise(seed.wrapping_add(8), 0., y, 1., 143.) - 21. * dx;
    if f.abs() < biome.opening + edge
        || m + f * 0.34 + edge > 0.52
        || ((h + 121.).rem_euclid(242.) - 121.).abs() < 23. + 10. * dx + edge * 48.
        || ((l + 157.).rem_euclid(314.) - 157.).abs() < 18. + 8. * dy + edge * 35.
    {
        return (AIR, None);
    }
    if noise(seed.wrapping_add(10), u, v, 44., 16.) + edge > biome.pocket_threshold {
        let deposits = &biome.pockets;
        let k = (noise(seed.wrapping_add(41), x, y, 90., 64.) * (deposits.len() as f64 * 0.5)
            + deposits.len() as f64 * 0.5) as usize
            % deposits.len();
        return (AIR, Some(deposits[k]));
    }
    if noise(seed.wrapping_add(9), x + y * 2., y, 17., 14.).abs() < biome.ore_width
        && grain + rough * 0.45 > 0.46
    {
        (ORE, None)
    } else {
        (ROCK, None)
    }
}
fn random(seed: u32, x: i32, y: i32) -> fastrand::Rng {
    fastrand::Rng::with_seed(
        ((x as u32 as u64) << 32 | y as u32 as u64)
            ^ (seed as u64).wrapping_mul(0x9e3779b97f4a7c15),
    )
}
fn candidate(seed: u32, i: i32, j: i32) -> (i32, i32, u32, fastrand::Rng) {
    let mut rng = random(seed.wrapping_add(73), i, j);
    (
        i * 144 + rng.i32(0..144),
        j * 114 + rng.i32(0..114),
        rng.u32(..),
        rng,
    )
}
struct Stamp<'a> {
    x: i32,
    y: i32,
    flip: i32,
    terrain: &'a mut [u8],
    fill: &'a mut [Option<Kind>],
}
impl Stamp<'_> {
    fn set(&mut self, u: i32, t: i32, m: u8, f: Option<Kind>) {
        let (x, y) = (self.x + u * self.flip, self.y + t);
        if (0..CW).contains(&x) && (0..CH).contains(&y) {
            let k = (x + CW * y) as usize;
            self.terrain[k] = m;
            self.fill[k] = f
        }
    }
    fn rect(&mut self, a: i32, b: i32, w: i32, h: i32, m: u8) {
        for x in a..a + w {
            for y in b..b + h {
                self.set(x, y, m, None)
            }
        }
    }
    fn bin(&mut self, a: i32, b: i32, w: i32, h: i32, m: Kind) {
        self.rect(a, b, w, h + 3, WOOD);
        self.rect(a + 3, b, w - 6, 3, AIR);
        for x in a + 3..a + w - 3 {
            for y in b + 3..b + h {
                self.set(x, y, AIR, Some(m))
            }
        }
        self.rect(a, b - 2, 3, 3, LAMP)
    }
    fn bridge(&mut self, a: i32, b: i32, w: i32) {
        self.rect(a, b, w, 2, WOOD);
        for k in 0..11 {
            for x in [a + k, a + w - 3 - k] {
                self.rect(x, b + 2 + k, 3, 2, WOOD)
            }
        }
        for x in [a + 7, a + w - 10] {
            self.rect(x + 1, b + 2, 1, 5, WOOD);
            self.rect(x, b + 7, 3, 3, LAMP)
        }
    }
    fn draw(&mut self, brushes: &[Brush]) {
        for b in brushes {
            let (x, y) = b.at;
            let (w, h) = b.size;
            for j in y.max(-self.y)..(y + h).min(CH - self.y) {
                for i in x..x + w {
                    self.set(i, j, b.tile, b.fill);
                }
            }
        }
    }
    fn make(&mut self, kind: u8, mut rng: fastrand::Rng, biome: &Biome) {
        let region = biome.style;
        if kind != 6 && rng.bool() {
            self.flip = -1
        }
        let radius = rng.i32(41..66);
        let r = radius as f32;
        let material = match kind {
            _ if region != regions::Region::Sump => *rng.choice(biome.deposits.iter()).unwrap(),
            0 => *rng.choice([Lava, Oil, Water].iter()).unwrap(),
            4 => *rng.choice([Water, Water, Oil, Lava].iter()).unwrap(),
            _ => Water,
        };
        let steps = rng.i32(2..6);
        // Regional landmarks use the same ranked world anchors as the mine.
        // Build their details in local coordinates so adjacent pages agree.
        if kind == 7 {
            use regions::Region::*;
            {
                for x in -radius..=radius {
                    let rim = (radius * radius - x * x) as f32;
                    let h = (rim.sqrt() * 0.76) as i32;
                    let bottom = h / 2 + 8;
                    self.rect(x, -h, 1, bottom + h, AIR);
                    self.rect(x, bottom, 1, 6, ROCK);
                    match region {
                        Rime => {
                            let point = (9 - (x.rem_euclid(21) - 10).abs()).max(0);
                            let length = (point * 3).min(h);
                            self.rect(x, -h - 4, 1, length + 4, ROCK);
                            for t in 1..=5 {
                                self.set(x, bottom - t, AIR, Some(Snow))
                            }
                        }
                        Caldera => {
                            let lip = (bottom - 8).max(0);
                            for t in lip..bottom {
                                self.set(x, t, AIR, Some(Lava))
                            }
                            if x.rem_euclid(28) < 11 {
                                self.rect(x, -h / 3, 1, bottom + h / 3, ROCK)
                            }
                        }
                        _ => {}
                    }
                }
                if region == Bloom {
                    for x in [-radius / 2, radius / 2] {
                        let y = rng.i32(-14..6);
                        self.rect(x - 2, y, 5, 48 - y, WOOD);
                        for u in -18i32..=18 {
                            let height = 10 - u * u / 36;
                            self.rect(x + u, y - height, 1, height + 1, WOOD);
                            if u % 7 == 0 {
                                self.set(x + u, y, LAMP, None)
                            }
                            self.set(x + u, y - height - 1, AIR, Some(Spore))
                        }
                    }
                }
                return;
            }
        }
        for i in 0..CW {
            for j in 0..CH {
                let (a, b) = ((i - self.x) * self.flip, j - self.y);
                let (x, y) = (a as f32, b as f32);
                let wave = 2. * (x / 5.).sin() + 1.3 * (y / 4.).cos();
                let foot = |cx: f32, base: f32, w: f32, sign: f32| {
                    let d = (y - base) * sign;
                    y.abs() < 67.
                        && x.abs() < 72.
                        && d >= 0.
                        && d < 33. + 3. * wave
                        && (x - cx).abs() < w - d * 0.33 + wave
                };
                let oval =
                    |w: f32, h: f32, offset: f32| (x / w).powi(2) + ((y + offset) / h).powi(2) < 1.;
                let mut paint = |m| self.set(a, b, m, None);
                match kind {
                    0 => {
                        let d = ((x + 6. * (y / 9.).sin()) / (r * 0.68)).powi(2)
                            + ((y + 4. * (x / 12.).sin()) / 22.).powi(2);
                        if d < 0.83 + wave * 0.04 {
                            self.set(a, b, AIR, (b > -13).then_some(material))
                        } else if d < 1.18 + wave * 0.04 {
                            paint(ROCK)
                        }
                    }
                    1 => {
                        if oval(64., 45., 3.) {
                            paint(AIR)
                        }
                        if foot(0., 23., (steps * 11) as f32, 1.) {
                            paint(ROCK)
                        }
                    }
                    2 => {
                        if ((x - 9. * (y / 20.).sin()).abs() < r - 13. + wave && b.abs() < 64)
                            || oval(r + 4., 29., 10.)
                        {
                            paint(AIR)
                        }
                        if foot(-r + 4., 3., 10., 1.) || foot(r - 5., 3., 10., 1.) {
                            paint(ROCK)
                        }
                    }
                    3 => {
                        if oval(48., 58., 0.) {
                            paint(AIR)
                        }
                        if foot(0., -23., 32., -1.) {
                            paint(ROCK)
                        }
                    }
                    4 => {
                        let d = (x / r).powi(2) + (y / 38.).powi(2);
                        if d < 0.94 {
                            self.set(a, b, AIR, (b >= -3).then_some(material))
                        } else if d < 1.2 && b >= -5 || foot(0., 23., r * 0.75, 1.) {
                            paint(ROCK)
                        }
                    }
                    5 => {
                        if oval(53., 65., 0.) {
                            paint(AIR)
                        }
                        if foot(0., 39., 38., 1.) {
                            paint(ROCK)
                        }
                    }
                    _ => {
                        if oval(94., 46., 10.) || ((-73..88).contains(&a) && (-31..16).contains(&b))
                        {
                            paint(AIR)
                        }
                        if (a - 30).abs() > 17
                            && (-78..88).contains(&a)
                            && b >= 16
                            && y < 39. + 9. * (x / 9.).cos() + 6. * (x / 4.).sin()
                        {
                            paint(ROCK)
                        }
                        if (x - 30. - 0.16 * (y - 16.)).abs() <= 18. && (16..86).contains(&b) {
                            paint(AIR)
                        }
                    }
                }
            }
        }
        match kind {
            0 => {}
            1 => {
                for k in 0..steps {
                    let a = -steps * 11 + 22 * k;
                    let b = 16 - 36 * k / (steps - 1);
                    self.rect(a, b, 23, 26 - b, ROCK);
                    self.bin(
                        a + 2,
                        b - 15,
                        18,
                        12,
                        *rng.choice(biome.deposits.iter()).unwrap(),
                    )
                }
            }
            2 => {
                for a in [-radius, radius - 9] {
                    self.rect(a, 0, 10, 25, ROCK)
                }
                self.bridge(-radius, 0, 2 * radius);
                if rng.f32() < 0.65 {
                    self.rect(-9, -1, rng.i32(12..29), 9, AIR)
                }
            }
            3 => {
                let span = rng.i32(12..26);
                for a in [-span + 1, span - 3] {
                    self.rect(a, -49, 2, 48, WOOD)
                }
                self.bin(
                    -span,
                    -12,
                    2 * span,
                    rng.i32(16..36),
                    *rng.choice(biome.deposits.iter()).unwrap(),
                )
            }
            4 => {
                self.rect(radius - 16, -8, 23, 25, AIR);
                self.rect(radius - 15, -8, 4, 27, WOOD);
                self.rect(radius - 15, -11, 4, 3, LAMP)
            }
            5 => {
                self.rect(-34, 39, 69, 9, ROCK);
                for a in [-30, 29] {
                    self.rect(a, -37, 3, 79, WOOD)
                }
                for k in 0..rng.i32(2..5) {
                    let len = rng.i32(33..50);
                    let a = if k % 2 == 1 { -30 } else { 32 - len };
                    let b = -31 + k * 21;
                    self.rect(a, b, len, 3, WOOD);
                    self.rect(a + 18, b + 3, 3, 3, LAMP)
                }
                self.bin(-8, -48, 29, 14, Water);
                self.rect(-3, -34, 4, 6, AIR)
            }
            _ => {
                // Overhanging rock and a hoist beam above the landing.
                for t in 0..22 {
                    self.rect(12 + t / 3, -62 + t, 32 - t * 2 / 3, 1, ROCK);
                }
                self.rect(15, -42, 26, 3, WOOD);
                self.bridge(9, 14, 42);
                self.bin(-67, -28, 36, 21, Sand);
                self.bin(54, -13, 27, 22, Water);
                for a in [-66, -51, 55, 77] {
                    self.rect(
                        a,
                        if a < 0 { -4 } else { 12 },
                        3,
                        if a < 0 { 21 } else { 5 },
                        WOOD,
                    )
                }
            }
        }
    }
}
pub fn generate(seed: u32, key: Cell) -> Page {
    generate_with(worldgen::active(), seed, key)
}
pub(crate) fn generate_with(map: &Map, seed: u32, (cx, cy): Cell) -> Page {
    let (x0, y0) = (cx * CW, cy * CH);
    let mut cells = vec![0; AREA];
    let mut fill = vec![None; AREA];
    for j in 0..CH {
        let biome = map.at(y0 + j);
        for i in 0..CW {
            let k = (j * CW + i) as usize;
            (cells[k], fill[k]) = caves(biome, seed, (x0 + i) as f64, (y0 + j) as f64)
        }
    }
    let mut stamp = |x: i32, y: i32, kind| {
        let mut stamp = Stamp {
            x: x - x0,
            y: y - y0,
            flip: 1,
            terrain: &mut cells,
            fill: &mut fill,
        };
        let mut rng = random(seed, x, y);
        match kind {
            Structure::Builtin(k) => stamp.make(k, rng, map.at(y)),
            Structure::Custom(k) => {
                if rng.bool() {
                    stamp.flip = -1;
                }
                stamp.draw(&map.structures[k]);
            }
        }
    };
    for i in (x0 - 72).div_euclid(144)..=(x0 + CW + 72).div_euclid(144) {
        for j in (y0 - 67).div_euclid(114)..=(y0 + CH + 67).div_euclid(114) {
            let (x, y, rank, mut pick) = candidate(seed, i, j);
            if (x - 154).abs() < 168 && (-131..154).contains(&(y - 80)) {
                continue;
            }
            if (i - 2..=i + 2).any(|a| {
                (j - 2..=j + 2).any(|b| {
                    let (u, t, r, _) = candidate(seed, a, b);
                    r > rank && (x - u).abs() < 146 && (y - t).abs() < 134
                })
            }) {
                continue;
            }
            let choices = &map.at(y).structures;
            if !choices.is_empty() {
                stamp(x, y, choices[pick.u8(0..choices.len() as u8) as usize])
            }
        }
    }
    if x0 < 250 && x0 + CW > 55 && y0 < 168 && y0 + CH > 5 {
        stamp(154, 80, Structure::Builtin(6))
    }
    // A traversable first hunting ground beyond the reservoir.
    for i in 0..CW {
        let x = x0 + i;
        if !(235..355).contains(&x) {
            continue;
        }
        let roof = 47 + (9. * (x as f32 * 0.12).sin() + 4. * (x as f32 * 0.27).cos()) as i32;
        for j in 0..CH {
            let y = y0 + j;
            if (roof..104).contains(&y) {
                let k = (i + j * CW) as usize;
                cells[k] = if y >= 96 { ROCK } else { AIR };
                fill[k] = None
            }
        }
    }
    regions::landscape(map, seed, (x0, y0), &mut cells, &mut fill);
    // Fixed structures are authored relative to travel sites, never mirrored.
    for layer in &map.biomes {
        for &(index, (dx, dy)) in &layer.landmarks {
            let (x, y) = (layer.site.x as i32 + dx - x0, layer.site.y as i32 + dy - y0);
            if (-72..CW + 72).contains(&x) && (-66..CH + 66).contains(&y) {
                Stamp {
                    x,
                    y,
                    flip: 1,
                    terrain: &mut cells,
                    fill: &mut fill,
                }
                .draw(&map.structures[index]);
            }
        }
    }
    let mut rng = random(seed, cx, cy);
    let mut p = vec![];
    for (k, m) in fill.into_iter().enumerate() {
        if let Some(m) = m {
            let pos =
                center((k as i32 % CW, k as i32 / CW)) + v(rng.f32() - 0.5, rng.f32() - 0.5) * 0.06;
            p.push(Particle::new(pos, m, rng.f32()))
        }
    }
    Page { cells, p }
}
