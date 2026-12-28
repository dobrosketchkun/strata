//! Particle materials, reactions, neighbor search and contact impulses.
use crate::materials::{self, Phase, Registry};
use crate::{cell, v, Cell, V};
use rapier2d::prelude::RigidBodyHandle;
use rayon::prelude::*;
use std::sync::Arc;
use Kind::*;
pub const LIMIT: usize = 60000;
pub const DT: f32 = 1. / 180.;
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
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
    // Internal IDs assigned to pack entries at startup. Files store stable keys.
    Pack1,
    Pack2,
    Pack3,
    Pack4,
    Pack5,
    Pack6,
    Pack7,
    Pack8,
    Pack9,
    Pack10,
    Pack11,
    Pack12,
    Pack13,
    Pack14,
    Pack15,
    Pack16,
    Pack17,
    Pack18,
    Pack19,
    Pack20,
    Pack21,
    Pack22,
    Pack23,
    Pack24,
    Pack25,
    Pack26,
    Pack27,
    Pack28,
    Pack29,
    Pack30,
    Pack31,
    Pack32,
    Pack33,
    Pack34,
    Pack35,
    Pack36,
}
pub(crate) const EXTRA: [Kind; 36] = [
    Pack1, Pack2, Pack3, Pack4, Pack5, Pack6, Pack7, Pack8, Pack9, Pack10, Pack11, Pack12, Pack13,
    Pack14, Pack15, Pack16, Pack17, Pack18, Pack19, Pack20, Pack21, Pack22, Pack23, Pack24, Pack25,
    Pack26, Pack27, Pack28, Pack29, Pack30, Pack31, Pack32, Pack33, Pack34, Pack35, Pack36,
];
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
        Self::new_in(p, kind, t, materials::registry())
    }
    pub(crate) fn new_in(p: V, kind: Kind, t: f32, pack: &Registry) -> Self {
        let prop = pack.properties(kind);
        let life = match prop.lifetime {
            Some([lo, hi]) => lo + t * (hi - lo),
            None if prop.phase == Phase::Grain => t * 0.06,
            None => 0.,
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
    fn transform(&mut self, into: Kind, i: usize, pack: &Registry) {
        let original = self.kind;
        // Stagger the lifetime of newly created vapors without consuming world RNG.
        let t = (i.wrapping_mul(71) % 101) as f32 * 0.01;
        let mut product = Self::new_in(self.p, into, t, pack);
        product.vel = self.vel;
        if pack.properties(into).phase == Phase::Grain {
            product.life = (i % 7) as f32 * 0.01;
        }
        if original == Lava && into == Sand {
            product.tag = 2;
        }
        *self = product;
    }
    fn thermal(&mut self, i: usize, pack: &Registry) {
        let prop = pack.properties(self.kind);
        if prop.lifetime.is_some() {
            self.life -= DT;
        }
        // Splinters are tagged sand produced by rigid timber fracture.
        if self.kind == Sand && self.tag == 1 && self.exposure > 0.85 {
            self.transform(Fire, i, pack);
        } else if let Some((_, into)) = prop.change.filter(|(after, _)| self.exposure > *after) {
            self.transform(into, i, pack);
        } else if let Some(into) = prop.decay.filter(|_| self.life <= 0.) {
            self.transform(into, i, pack);
        }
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
    pub(crate) pack: Arc<Registry>,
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
        Self::with_materials(size, vent, materials::shared().clone())
    }
    pub(crate) fn with_materials(size: Cell, vent: bool, pack: Arc<Registry>) -> Self {
        let (w, h) = (size.0 as usize, size.1 as usize);
        // Round up partial edge buckets before adding the one-bucket search halo.
        let stride = w.div_ceil(2) + 2;
        let tw = w.div_ceil(5) + 2;
        Self {
            pack,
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
        let physics = &self.pack.physics;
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
            if physics[q.kind as usize].phase == Phase::Liquid && self.liquid[k] & 2 == 0 {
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
        let present = p.iter().fold(0u64, |mask, q| mask | q.kind.bit());
        let mut active = 0;
        for (i, &trigger) in self.pack.triggers.iter().enumerate() {
            if trigger & present != 0 {
                active |= 1u64 << i;
            }
        }
        if active & present == 0 {
            return;
        }
        self.index(p);
        let pack = &self.pack;
        // Read the same neighborhood for all particles, then commit together.
        let mut out = vec![None; p.len()];
        parallel(&mut out, |i, result| {
            let q = p[i];
            if active & q.kind.bit() == 0 {
                return;
            }
            let mut bits = 0;
            neighbors(q.p, self.stride, &self.head, &self.next, |j| {
                if i != j && q.p.distance_squared(p[j].p) < 3.61 {
                    bits |= p[j].kind.bit();
                }
            });
            for rule in &pack.rules[q.kind as usize] {
                if bits & rule.near != 0
                    && rule.tag.is_none_or(|tag| tag == q.tag)
                    && i.wrapping_add(cycle).is_multiple_of(rule.every)
                {
                    *result = Some(rule.into);
                    return;
                }
            }
            if q.kind == Spark && bits & pack.hot != 0 {
                *result = Some(Spark);
            }
        });
        for (i, (q, product)) in p.iter_mut().zip(out).enumerate() {
            if let Some(into) = product {
                if into == q.kind {
                    q.exposure = 1.;
                } else {
                    q.transform(into, i, pack);
                }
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
            let pack = &self.pack;
            let physics = &pack.physics;
            let water = &physics[Water as usize];
            timer.split(|t| &mut t.grid);
            let (head, next, stride) = (&self.head, &self.next, self.stride);
            let density = |i: usize, near: &mut Neighborhood| {
                let q = p[i];
                near.density = 0.;
                near.count = u8::MAX;
                let k = q.p.x as usize / 2 + 1 + (q.p.y as usize / 2 + 1) * stride;
                if physics[q.kind as usize].phase == Phase::Gas
                    || (wind == 0. && self.liquid[k] == 0)
                {
                    return;
                }
                let mut count = 0;
                let mut rho = 0.;
                let mut water_only = q.kind == Water && water.heat == 0.;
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
                    if physics[p[j].kind as usize].phase != Phase::Gas {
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
                let a = &physics[m as usize];
                let mut acc = if a.phase == Phase::Gas {
                    v(
                        wind * 1.6 + 14. * (q.p.y * 0.19 + q.life * 3. + i as f32 * 0.37).sin(),
                        -a.rise,
                    )
                } else {
                    v(if m == Float { wind * 0.25 } else { 0. }, g * a.gravity)
                } - vel * a.drag;
                let (mut wet, mut fuel, mut heat) = (false, false, 0f32);
                let liquid_force = |j: usize, n: V, r: f32, rel: V, mu: f32| {
                    let w = 1. - r * 0.5;
                    let f = pressure * (near[i].density + near[j].density - 4.85).max(0.);
                    n * (f * w + 5000. * (0.87 - r).max(0.)) + mu * w * rel
                };
                let mut interact = |j: usize, d: V, d2: f32| {
                    let other = p[j];
                    if m == Sand
                        && other.kind == Sand
                        && cohesion == 0.
                        && a.cohesion == 0.
                        && !a.wet
                        && a.heat == 0.
                        && d2 >= 1.08 * 1.08
                    {
                        return;
                    }
                    let r = (d2 + 1e-8).sqrt();
                    let n = d / r;
                    let o = other.kind;
                    let b = &physics[o as usize];
                    heat = heat.max(b.heat);
                    wet |= b.wet;
                    fuel |= b.fuel;
                    if a.phase == Phase::Gas {
                        acc += n
                            * (2. - r)
                            * if b.phase == Phase::Gas {
                                75.
                            } else if matches!(o, Sand | Water | Blood | Meat) {
                                45.
                            } else {
                                0.
                            };
                        return;
                    }
                    if b.phase == Phase::Gas {
                        return;
                    }
                    let rel = other.vel - vel;
                    let w = 1. - r * 0.5;
                    if matches!((m, o), (Water, Sand) | (Sand, Water)) {
                        let f = pressure
                            * (near[if m == Water { i } else { j }].density - 2.425).max(0.);
                        acc += (n * (0.72 * f * w + 1800. * (0.58 - r).max(0.))
                            + visc.min(14.) * w * rel)
                            / a.mass
                    } else if a.phase == Phase::Grain && b.phase == Phase::Grain {
                        if r < 1.08 {
                            let normal = rel.dot(n);
                            let load = (18000. * (1.08 - r) + 32. * normal).max(0.);
                            let tan = rel - n * normal;
                            acc +=
                                load * n + tan * (friction * load / (tan.length() + 0.01)).min(27.)
                        } else if r < 1.6 {
                            let attraction = if m == o { a.cohesion } else { 0. };
                            acc -= n * (cohesion + attraction)
                        }
                    } else {
                        let mu = visc + a.viscosity.max(b.viscosity);
                        acc += liquid_force(j, n, r, rel, mu) / a.mass
                    }
                };
                if let Some(ids) = near.get(i).and_then(Neighborhood::contacts) {
                    if near[i].water_only {
                        // Same pressure and viscosity without the material dispatch.
                        for &j in ids {
                            let j = j as usize;
                            let d = q.p - p[j].p;
                            let r = (d.length_squared() + 1e-8).sqrt();
                            acc +=
                                liquid_force(j, d / r, r, p[j].vel - vel, visc + water.viscosity)
                                    / water.mass;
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
                if wind != 0. && a.phase != Phase::Gas {
                    acc.x += wind * (2.2 - near[i].density).max(0.)
                }
                if m == Fire && fuel {
                    acc += v(0., 44.) - vel * 12.
                }
                let rate = if a.heat > 0. {
                    if wet {
                        1.
                    } else {
                        -0.25
                    }
                } else if a.change.is_some() || (m == Sand && q.tag == 1) {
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
                    q.thermal(i, pack);
                    let m = q.kind;
                    let props = &physics[m as usize];
                    let radius = 0.51
                        + if props.phase == Phase::Grain {
                            q.life
                        } else {
                            0.
                        };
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
                                if props.phase == Phase::Grain {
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
                                                * if props.phase == Phase::Grain {
                                                    props.mass
                                                } else if props.phase == Phase::Gas {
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
