//! Particle materials, reactions, neighbor search and contact impulses.
use crate::{cell, v, Cell, V};
use rapier2d::prelude::RigidBodyHandle;
use rayon::prelude::*;
use Kind::*;
pub const LIMIT: usize = 60000;
pub const DT: f32 = 1. / 180.;
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Water,
    Sand,
    Oil,
    Fire,
    Smoke,
    Steam,
    Gas,
    Lava,
    Snow,
    Burning,
    Ore,
    Gold,
    Spore,
    Frost,
    Float,
    Spark,
    Elixir,
    Gel,
    Etch,
    Blood,
    Meat,
    Salt,
    Brine,
    Resin,
    Ash,
    Mud,
    Glow,
}
pub const KINDS: [Kind; 27] = [
    Water, Sand, Oil, Fire, Smoke, Steam, Gas, Lava, Snow, Burning, Ore, Gold, Spore, Frost, Float,
    Spark, Elixir, Gel, Etch, Blood, Meat, Salt, Brine, Resin, Ash, Mud, Glow,
];
pub const NAMES: [&str; KINDS.len()] = [
    "Water",
    "Sand",
    "Oil",
    "Fire",
    "Smoke",
    "Steam",
    "Fuel gas",
    "Lava",
    "Snow",
    "Burning oil",
    "Ore",
    "Gold",
    "Spore",
    "Frost salt",
    "Sky dust",
    "Sparkpowder",
    "Elixir",
    "Gel",
    "Etchant",
    "Blood",
    "Meat",
    "Salt",
    "Brine",
    "Resin",
    "Ash",
    "Mud",
    "Sun dust",
];
pub const COLORS: [u32; KINDS.len()] = [
    0x45bafa, 0xf4c05d, 0xbc94ed, 0xff873c, 0x98a4b7, 0xc5effa, 0x96d562, 0xfa4930, 0xe9f5ff,
    0xffbf38, 0xed789a, 0xffea42, 0xa2dc45, 0x97e5ff, 0xc697ff, 0xff624b, 0xff4db4, 0x24ce85,
    0xd7f345, 0xc21e39, 0xfa766c, 0xfff5dc, 0x64ded0, 0xee9033, 0x90909c, 0x96613e, 0xffdf6b,
];
impl Kind {
    pub fn grain(self) -> bool {
        matches!(
            self,
            Sand | Snow | Ore | Gold | Spore | Frost | Float | Spark | Meat | Salt | Ash | Glow
        )
    }
    fn air(self) -> bool {
        matches!(self, Fire | Smoke | Steam | Gas)
    }
    pub fn hot(self) -> bool {
        matches!(self, Fire | Burning | Lava)
    }
    fn mass(self) -> f32 {
        match self {
            Snow => 0.58,
            Gold => 5.,
            Lava => 2.1,
            Oil | Burning => 0.68,
            Blood => 1.06,
            Ash => 0.55,
            Brine => 1.24,
            Resin => 0.93,
            Mud => 1.65,
            Meat => 1.35,
            _ if self.grain() => 2.5,
            _ => 1.,
        }
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Particle {
    pub p: V,
    pub vel: V,
    pub kind: Kind,
    pub life: f32,
    pub tag: u8,
    pub exposure: f32,
}
impl Particle {
    pub fn new(p: V, kind: Kind, t: f32) -> Self {
        let life = match kind {
            Fire => 1.6 + t * 1.2,
            Steam => 9. + 6. * t,
            Smoke => 24. + 14. * t,
            Burning => 3. + 2. * t,
            _ if kind.grain() => t * 0.06,
            _ => 0.,
        };
        Self {
            p,
            vel: V::ZERO,
            kind,
            life,
            tag: 0,
            exposure: 0.,
        }
    }
    fn thermal(&mut self, i: usize) {
        let e = self.exposure;
        if matches!(self.kind, Fire | Smoke | Steam | Burning) {
            self.life -= DT
        }
        let (m, life) = match self.kind {
            Fire if self.life <= 0. || e > 0.12 => (Smoke, 24. + (i % 14) as f32),
            Steam if self.life <= 0. => (Water, 0.),
            Gas if e > 0.14 => (Fire, 1.6 + (i % 9) as f32 * 0.1),
            Water | Blood if e > 0.75 => (Steam, 9. + (i % 7) as f32),
            Brine if e > 0.8 => (Salt, 0.03),
            Mud if e > 0.55 => (Sand, 0.03),
            Resin if e > 0.45 => (Burning, 5. + (i % 23) as f32 * 0.1),
            Meat if e > 1.4 => (Smoke, 16. + (i % 9) as f32),
            Snow if e > 0.24 => (Water, 0.),
            Oil if e > 0.3 => (Burning, 3. + (i % 21) as f32 * 0.1),
            Burning if e > 0.55 => (Oil, 0.),
            Burning if self.life <= 0. => (Smoke, 24. + (i % 14) as f32),
            Lava if e > 0.65 => {
                self.tag = 2;
                (Sand, (i % 7) as f32 * 0.01)
            }
            Sand if self.tag == 1 && e > 0.85 => {
                self.tag = 0;
                (Fire, 2.)
            }
            _ => return,
        };
        if matches!(self.kind, Blood | Meat) {
            self.tag = 0;
        }
        self.kind = m;
        self.life = life;
        self.exposure = 0.;
    }
}
#[derive(Clone, Copy)]
pub struct Box2 {
    pub p: V,
    pub half: V,
    pub axis: V,
    pub vel: V,
    pub owner: Option<RigidBodyHandle>,
}
impl Box2 {
    pub fn fixed(p: V, half: V) -> Self {
        Self {
            p,
            half,
            axis: V::X,
            vel: V::ZERO,
            owner: None,
        }
    }
}
pub type Impulses = Vec<(RigidBodyHandle, V, V)>;
pub struct Solver {
    size: V,
    vent: bool,
    stride: usize,
    head: Vec<usize>,
    next: Vec<usize>,
    liquid: Vec<u8>,
    density: Vec<f32>,
    delta: Vec<(V, f32)>,
    tiles: Vec<Vec<usize>>,
    tw: usize,
}
impl Solver {
    pub fn new(size: Cell, vent: bool) -> Self {
        let (w, h) = (size.0 as usize, size.1 as usize);
        // Round up partial edge buckets before adding the one-bucket search halo.
        let stride = w.div_ceil(2) + 2;
        let tw = w.div_ceil(5) + 2;
        Self {
            size: crate::xy(size),
            vent,
            stride,
            tw,
            head: vec![0; stride * (h.div_ceil(2) + 2)],
            next: vec![],
            liquid: vec![0; stride * (h.div_ceil(2) + 2)],
            density: vec![],
            delta: vec![],
            tiles: vec![vec![]; tw * (h.div_ceil(5) + 2)],
        }
    }
    fn index(&mut self, p: &[Particle]) {
        self.head.fill(usize::MAX);
        self.liquid.fill(0);
        self.next.resize(p.len(), 0);
        for (i, q) in p.iter().enumerate() {
            let k = (q.p.x as usize / 2 + 1) + (q.p.y as usize / 2 + 1) * self.stride;
            self.next[i] = self.head[k];
            self.head[k] = i;
            // Grain contacts use friction, not pressure. Mark the nine buckets
            // in which a grain could interact with this liquid before skipping
            // its density pass. Recompute for every substep, including splashes.
            if !q.kind.grain() && !q.kind.air() && self.liquid[k] & 2 == 0 {
                for row in [k - self.stride, k, k + self.stride] {
                    self.liquid[row - 1] |= 1;
                    self.liquid[row] |= 1;
                    self.liquid[row + 1] |= 1;
                }
                self.liquid[k] = 2;
            }
        }
    }
    pub fn react(&mut self, p: &mut [Particle], cycle: usize) {
        // Only these combinations have a reaction. A lone pocket of sparkpowder
        // should not require a neighbor search for every grain in the world.
        let mut present = 0u32;
        for q in p.iter() {
            present |= 1 << q.kind as u8;
        }
        let exists = |k: Kind| present & (1 << k as u8) != 0;
        let heated = exists(Fire) || exists(Burning) || exists(Lava);
        let reacts = |kind| match kind {
            Sand => exists(Elixir),
            Water => exists(Frost) || exists(Spore) || exists(Gel) || exists(Salt) || exists(Ash),
            Snow => exists(Brine),
            Salt | Ash => exists(Water),
            Glow => exists(Oil),
            Lava => exists(Frost),
            Frost | Gel | Ore => heated,
            Spore | Float | Etch => exists(Water),
            Spark => exists(Water) || heated,
            _ => false,
        };
        if !KINDS.iter().any(|&k| exists(k) && reacts(k)) {
            return;
        }
        self.index(p);
        let mut out = vec![None; p.len()];
        parallel(&mut out, |i, result| {
            let q = p[i];
            if !reacts(q.kind) {
                return;
            }
            let mut bits = 0u32;
            neighbors(q.p, self.stride, &self.head, &self.next, |j| {
                if i != j && q.p.distance_squared(p[j].p) < 3.61 {
                    bits |= 1 << p[j].kind as u8
                }
            });
            let has = |k: Kind| bits & (1 << k as u8) != 0;
            let hot = has(Fire) || has(Lava) || has(Burning);
            let m = match q.kind {
                Sand if q.tag == 0 && has(Elixir) => Ore,
                Ore if hot => Gold,
                Salt if has(Water) => Brine,
                Water if has(Salt) => Brine,
                Snow if has(Brine) => Water,
                Ash if has(Water) => Mud,
                Water if has(Ash) => Mud,
                Glow if has(Oil) => Spark,
                Water if has(Frost) => Snow,
                Water if (has(Spore) || has(Gel)) && (i + cycle).is_multiple_of(3) => Gel,
                Spore if has(Water) => Gel,
                Gel if hot => Gas,
                Float if has(Water) => Sand,
                Frost if hot => Water,
                Lava if has(Frost) => Sand,
                Etch if has(Water) => Water,
                Spark if has(Water) => Sand,
                m => m,
            };
            *result = Some((m, hot))
        });
        for (i, (q, result)) in p.iter_mut().zip(out).enumerate() {
            let Some((m, hot)) = result else { continue };
            if q.kind != m {
                q.tag = if q.kind == Lava { 2 } else { 0 };
                q.kind = m;
                q.life = if m.grain() { (i % 7) as f32 * 0.01 } else { 0. };
                q.exposure = 0.
            } else if m == Spark && hot {
                q.exposure = 1.
            }
        }
    }
    pub fn advance(&mut self, p: &mut [Particle], boxes: &[Box2], params: [f32; 6]) -> Impulses {
        let mut impulses = vec![];
        if p.is_empty() {
            return impulses;
        }
        let [g, pressure, visc, friction, cohesion, wind] = params;
        for tile in &mut self.tiles {
            tile.clear()
        }
        for (i, b) in boxes.iter().enumerate() {
            let (x, y) = cell(b.p / 5.);
            if x >= -1
                && y >= -1
                && x + 1 < self.tw as i32
                && y + 1 < (self.tiles.len() / self.tw) as i32
            {
                self.tiles[(x + 1) as usize + (y + 1) as usize * self.tw].push(i)
            }
        }
        self.density.resize(p.len(), 0.);
        self.delta.resize(p.len(), (V::ZERO, 0.));
        for _ in 0..3 {
            self.index(p);
            let (head, next, stride) = (&self.head, &self.next, self.stride);
            let density = |i: usize, r: &mut f32| {
                let q = p[i];
                *r = 0.;
                let k = q.p.x as usize / 2 + 1 + (q.p.y as usize / 2 + 1) * stride;
                if q.kind.air() || (wind == 0. && self.liquid[k] == 0) {
                    return;
                }
                neighbors(q.p, stride, head, next, |j| {
                    let d = q.p.distance_squared(p[j].p);
                    if d < 4. && !p[j].kind.air() {
                        let volume = if q.kind == Water && p[j].kind == Sand {
                            1.45
                        } else {
                            1.
                        };
                        *r += volume * (1. - d.sqrt() * 0.5).powi(2)
                    }
                })
            };
            parallel(&mut self.density, density);
            let rho = &self.density;
            let forces = |i: usize, res: &mut (V, f32)| {
                let q = p[i];
                let (m, vel) = (q.kind, q.vel);
                let mut acc = if m.air() {
                    let rise = match m {
                        Steam => 51.,
                        Gas => 18.,
                        Fire => 40.,
                        _ => 32.,
                    };
                    v(
                        wind * 1.6 + 14. * (q.p.y * 0.19 + q.life * 3. + i as f32 * 0.37).sin(),
                        -rise,
                    ) - vel * 2.3
                } else if m == Float {
                    v(wind * 0.25, -g * 0.75) - vel * 1.8
                } else {
                    v(0., g)
                        - vel
                            * match m {
                                Gel => 5.,
                                Lava => 3.,
                                Resin => 4.,
                                Mud => 7.,
                                Ash => 2.8,
                                Snow => 2.,
                                Sand | Blood => 0.75,
                                Meat => 1.5,
                                _ => 0.,
                            }
                };
                let (mut wet, mut fuel, mut heat) = (false, false, 0f32);
                neighbors(q.p, stride, head, next, |j| {
                    let other = p[j];
                    let d = q.p - other.p;
                    let d2 = d.length_squared();
                    if i == j || d2 >= 4. {
                        return;
                    }
                    if m == Sand && other.kind == Sand && cohesion == 0. && d2 >= 1.08 * 1.08 {
                        return;
                    }
                    let r = (d2 + 1e-8).sqrt();
                    let n = d / r;
                    let o = other.kind;
                    if o.hot() {
                        heat = heat.max(if o == Lava { 2.5 } else { 1. })
                    }
                    wet |= matches!(o, Water | Snow | Blood | Brine);
                    fuel |= matches!(o, Oil | Gas | Resin);
                    if m.air() {
                        acc += n
                            * (2. - r)
                            * if o.air() {
                                75.
                            } else if matches!(o, Sand | Water | Blood | Meat) {
                                45.
                            } else {
                                0.
                            };
                        return;
                    }
                    if o.air() {
                        return;
                    }
                    let rel = other.vel - vel;
                    let w = 1. - r * 0.5;
                    if matches!((m, o), (Water, Sand) | (Sand, Water)) {
                        let f = pressure * (rho[if m == Water { i } else { j }] - 2.425).max(0.);
                        acc += (n * (0.72 * f * w + 1800. * (0.58 - r).max(0.))
                            + visc.min(14.) * w * rel)
                            / m.mass()
                    } else if m.grain() && o.grain() {
                        if r < 1.08 {
                            let normal = rel.dot(n);
                            let load = (18000. * (1.08 - r) + 32. * normal).max(0.);
                            let tan = rel - n * normal;
                            acc +=
                                load * n + tan * (friction * load / (tan.length() + 0.01)).min(27.)
                        } else if r < 1.6 {
                            let attraction = match (m, o) {
                                (Snow, Snow) => 34.,
                                (Meat, Meat) => 170.,
                                _ => 0.,
                            };
                            acc -= n * (cohesion + attraction)
                        }
                    } else {
                        let f = pressure * (rho[i] + rho[j] - 4.85).max(0.);
                        let mu = visc
                            + if matches!(m, Mud | Resin) || matches!(o, Mud | Resin) {
                                28.
                            } else if matches!(m, Lava | Gel) || matches!(o, Lava | Gel) {
                                18.
                            } else if m == Blood || o == Blood {
                                6.
                            } else {
                                0.
                            };
                        acc += (n * (f * w + 5000. * (0.87 - r).max(0.)) + mu * w * rel) / m.mass()
                    }
                });
                if !m.air() {
                    acc.x += wind * (2.2 - rho[i]).max(0.)
                }
                if m == Fire && fuel {
                    acc += v(0., 44.) - vel * 12.
                }
                let rate = if m.hot() {
                    if wet {
                        1.
                    } else {
                        -0.25
                    }
                } else if matches!(
                    m,
                    Oil | Water | Snow | Gas | Blood | Meat | Brine | Mud | Resin
                ) || (m == Sand && q.tag == 1)
                {
                    if heat > 0. {
                        heat
                    } else {
                        -0.14
                    }
                } else {
                    0.
                };
                *res = (acc * DT, (q.exposure + DT * rate).max(0.))
            };
            parallel(&mut self.delta, forces);
            // Collision queries only read the boxes. Accumulate impulses per
            // batch, then apply them in particle order on the physics thread.
            let integrate = |offset: usize, batch: &mut [Particle], impulses: &mut Impulses| {
                for (local, q) in batch.iter_mut().enumerate() {
                    let i = offset + local;
                    let (dv, e) = self.delta[i];
                    q.exposure = e;
                    q.thermal(i);
                    let m = q.kind;
                    let radius = 0.51 + if m.grain() { q.life } else { 0. };
                    q.vel = (q.vel + dv).clamp_length_max(125.);
                    q.p += q.vel * DT;
                    let (x, y) = cell(q.p.clamp(V::ZERO, self.size - V::ONE) / 5.);
                    for row in y..y + 3 {
                        for col in x..x + 3 {
                            for &k in &self.tiles[row as usize * self.tw + col as usize] {
                                let b = boxes[k];
                                let d = q.p - b.p;
                                let t = b.axis.perp();
                                let local = v(d.dot(b.axis), d.dot(t));
                                let gap = local.abs() - b.half;
                                if gap.max_element() >= radius {
                                    continue;
                                }
                                let n = if gap.y > gap.x {
                                    t * (local.y + 0.00001).signum()
                                } else {
                                    b.axis * (local.x + 0.00001).signum()
                                };
                                q.p += n * (radius - gap.max_element());
                                let rel = q.vel - b.vel;
                                let speed = (-rel.dot(n)).max(0.);
                                let mut change = speed * n;
                                if m.grain() {
                                    let tan = rel + change;
                                    change -=
                                        tan * (friction * speed / (tan.length() + 0.001)).min(1.)
                                }
                                q.vel += change;
                                if let Some(owner) = b.owner {
                                    if speed > 0. {
                                        impulses.push((
                                            owner,
                                            -change
                                                * if m.grain() {
                                                    m.mass()
                                                } else if m.air() {
                                                    0.01
                                                } else {
                                                    1.
                                                },
                                            b.p,
                                        ))
                                    }
                                }
                            }
                        }
                    }
                    for a in 0..2 {
                        if q.p[a] < radius || q.p[a] > self.size[a] - radius {
                            if self.vent && m == Smoke {
                                q.life = 0.
                            }
                            q.p[a] = q.p[a].clamp(radius, self.size[a] - radius);
                            q.vel[a] = 0.;
                        }
                    }
                }
            };
            if p.len() < 3000 {
                integrate(0, p, &mut impulses);
            } else {
                const BATCH: usize = 1024;
                let batches: Vec<_> = p
                    .par_chunks_mut(BATCH)
                    .enumerate()
                    .map(|(i, batch)| {
                        let mut local = Vec::new();
                        integrate(i * BATCH, batch, &mut local);
                        local
                    })
                    .collect();
                impulses.extend(batches.into_iter().flatten());
            }
        }
        impulses
    }
}
#[inline(always)]
fn neighbors(p: V, stride: usize, head: &[usize], next: &[usize], mut f: impl FnMut(usize)) {
    let k = p.x as usize / 2 + p.y as usize / 2 * stride;
    for row in [k, k + stride, k + 2 * stride] {
        for mut j in head[row..row + 3].iter().copied() {
            while j != usize::MAX {
                f(j);
                j = next[j]
            }
        }
    }
}
fn parallel<T: Send>(a: &mut [T], f: impl Fn(usize, &mut T) + Sync + Send) {
    if a.len() < 3000 {
        a.iter_mut().enumerate().for_each(|(i, x)| f(i, x))
    } else {
        a.par_iter_mut()
            .with_min_len(1024)
            .enumerate()
            .for_each(|(i, x)| f(i, x))
    }
}
