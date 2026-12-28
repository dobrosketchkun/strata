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

// Positions stay fixed between the density and force passes. Cache contacts in
// grid traversal order so the second pass can skip out-of-range candidates.
// 29 16-bit indices keep each record at 64 bytes. An invalid count
// selects the complete grid search, so this capacity never limits contacts.
#[derive(Clone, Copy, Default)]
struct Neighborhood {
    density: f32,
    count: u8,
    water_only: bool,
    ids: [u16; 29],
}

impl Neighborhood {
    fn contacts(&self) -> Option<&[u16]> {
        self.ids.get(..self.count as usize)
    }
}

pub struct Solver {
    size: V,
    vent: bool,
    stride: usize,
    head: Vec<usize>,
    next: Vec<usize>,
    liquid: Vec<u8>,
    neighborhoods: Vec<Neighborhood>,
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
            neighborhoods: vec![],
            delta: vec![],
            tiles: vec![vec![]; tw * (h.div_ceil(5) + 2)],
        }
    }
    fn index(&mut self, p: &[Particle]) -> bool {
        let mut has_liquid = false;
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
                has_liquid = true;
                for row in [k - self.stride, k, k + self.stride] {
                    self.liquid[row - 1] |= 1;
                    self.liquid[row] |= 1;
                    self.liquid[row + 1] |= 1;
                }
                self.liquid[k] = 2;
            }
        }
        has_liquid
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
        self.advance_timed(p, boxes, params, &mut crate::profile::Timer::new(None))
    }
    pub(crate) fn advance_timed(
        &mut self,
        p: &mut [Particle],
        boxes: &[Box2],
        params: [f32; 6],
        timer: &mut crate::profile::Timer<'_>,
    ) -> Impulses {
        // Public solver callers can provide slices larger than the desktop budget.
        let cache_ids = p.len() <= u16::MAX as usize;
        self.step(p, boxes, params, timer, cache_ids)
    }
    fn step(
        &mut self,
        p: &mut [Particle],
        boxes: &[Box2],
        params: [f32; 6],
        timer: &mut crate::profile::Timer<'_>,
        cache_ids: bool,
    ) -> Impulses {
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
        self.delta.resize(p.len(), (V::ZERO, 0.));
        for _ in 0..3 {
            // Without liquid or wind, no force depends on pressure. Always
            // rebuild the grid because heat can change the materials mid-tick.
            let needs_density = self.index(p) || wind != 0.;
            timer.split(|t| &mut t.grid);
            let (head, next, stride) = (&self.head, &self.next, self.stride);
            let density = |i: usize, near: &mut Neighborhood| {
                let q = p[i];
                near.density = 0.;
                near.count = u8::MAX;
                let k = q.p.x as usize / 2 + 1 + (q.p.y as usize / 2 + 1) * stride;
                if q.kind.air() || (wind == 0. && self.liquid[k] == 0) {
                    return;
                }
                let mut count = 0;
                let mut rho = 0.;
                let mut water_only = q.kind == Water;
                neighbors(q.p, stride, head, next, |j| {
                    let d = q.p.distance_squared(p[j].p);
                    if d >= 4. {
                        return;
                    }
                    if i != j {
                        water_only &= p[j].kind == Water;
                        if let Some(id) = near.ids.get_mut(count) {
                            *id = j as u16;
                        }
                        count += 1;
                    }
                    if !p[j].kind.air() {
                        let volume = if q.kind == Water && p[j].kind == Sand {
                            1.45
                        } else {
                            1.
                        };
                        rho += volume * (1. - d.sqrt() * 0.5).powi(2)
                    }
                });
                near.density = rho;
                if cache_ids && count <= near.ids.len() {
                    near.count = count as u8;
                    near.water_only = water_only;
                }
            };
            let near = if needs_density {
                self.neighborhoods.resize(p.len(), Neighborhood::default());
                parallel(&mut self.neighborhoods, density);
                self.neighborhoods.as_slice()
            } else {
                &[]
            };
            timer.split(|t| &mut t.density);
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
                let liquid_force = |j: usize, n: V, r: f32, rel: V, mu: f32| {
                    let w = 1. - r * 0.5;
                    let f = pressure * (near[i].density + near[j].density - 4.85).max(0.);
                    n * (f * w + 5000. * (0.87 - r).max(0.)) + mu * w * rel
                };
                let mut interact = |j: usize, d: V, d2: f32| {
                    let other = p[j];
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
                        let f = pressure
                            * (near[if m == Water { i } else { j }].density - 2.425).max(0.);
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
                        acc += liquid_force(j, n, r, rel, mu) / m.mass()
                    }
                };
                if let Some(ids) = near.get(i).and_then(Neighborhood::contacts) {
                    if near[i].water_only {
                        // Same pressure and viscosity without the material dispatch.
                        for &j in ids {
                            let j = j as usize;
                            let d = q.p - p[j].p;
                            let r = (d.length_squared() + 1e-8).sqrt();
                            acc += liquid_force(j, d / r, r, p[j].vel - vel, visc) / Water.mass();
                        }
                    } else {
                        for &j in ids {
                            let j = j as usize;
                            let d = q.p - p[j].p;
                            interact(j, d, d.length_squared());
                        }
                    }
                } else {
                    // Air, dry grains, large input slices and crowded contacts
                    // all use the original, unbounded grid walk.
                    neighbors(q.p, stride, head, next, |j| {
                        let d = q.p - p[j].p;
                        let d2 = d.length_squared();
                        if i != j && d2 < 4. {
                            interact(j, d, d2);
                        }
                    });
                }
                if wind != 0. && !m.air() {
                    acc.x += wind * (2.2 - near[i].density).max(0.)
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
            timer.split(|t| &mut t.forces);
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
            timer.split(|t| &mut t.integrate);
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

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMS: [f32; 6] = [96., 850., 10., 0.85, 0., 0.];

    #[test]
    fn cached_contacts_match_full_grid_walk() {
        let mut cached = Solver::new((91, 91), false);
        let mut grid = Solver::new((91, 91), false);
        let mut rng = fastrand::Rng::with_seed(19);
        let mut particles = Vec::new();
        for i in 0..4096 {
            let pos = v(5. + (i % 64) as f32 * 1.08, 5. + (i / 64) as f32 * 1.08);
            let mut q = Particle::new(pos, Water, 0.);
            q.vel = v(rng.f32() - 0.5, rng.f32() - 0.5) * 8.;
            particles.push(q);
        }
        let mut block = Box2::fixed(v(51., 42.), v(2., 2.));
        block.owner = Some(RigidBodyHandle::from_raw_parts(1, 0));
        for stage in 0..4 {
            // Reuse both solvers as wet regions turn dry and then refill.
            for (i, q) in particles.iter_mut().enumerate() {
                let kind = match stage {
                    0 => Water,
                    1 | 2 => {
                        if i % 7 == 0 {
                            Smoke
                        } else {
                            Sand
                        }
                    }
                    _ => KINDS[rng.usize(..KINDS.len())],
                };
                let vel = q.vel;
                *q = Particle::new(q.p, kind, rng.f32());
                q.vel = vel;
            }
            let mut reference = particles.clone();
            let mut params = PARAMS;
            if stage == 2 {
                params[5] = 8.;
            }
            for _ in 0..6 {
                let actual = cached.advance(&mut particles, &[block], params);
                let expected = grid.step(
                    &mut reference,
                    &[block],
                    params,
                    &mut crate::profile::Timer::new(None),
                    false,
                );
                assert_eq!(actual, expected);
                for (a, b) in particles.iter().zip(&reference) {
                    assert_eq!(
                        (a.p, a.vel, a.kind, a.tag, a.life, a.exposure),
                        (b.p, b.vel, b.kind, b.tag, b.life, b.exposure)
                    );
                }
            }
            if stage == 0 {
                assert!(cached
                    .neighborhoods
                    .iter()
                    .any(|n| n.water_only && n.contacts().is_some_and(|ids| !ids.is_empty())));
            }
        }
    }

    #[test]
    fn packed_contacts_keep_heat_beyond_the_inline_capacity() {
        let mut solver = Solver::new((30, 30), false);
        for count in [30, 31, 40, 30] {
            // The grid visits the first particle last. Air transfers heat even
            // though its mass is excluded from the density sum.
            let mut p = vec![Particle::new(v(10., 10.), Water, 0.); count];
            p[0] = Particle::new(p[0].p, Fire, 0.);
            solver.advance(&mut p, &[], PARAMS);
            let near = &solver.neighborhoods[1];
            assert_eq!(near.contacts().is_some(), count == 30);
            assert_eq!(near.density, (count - 1) as f32);
            assert!(p[1].exposure > 0.);
        }
    }
}
