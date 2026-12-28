use crate::engine::script::{self, Effect, Instance, Role, Signals};
use crate::entities::{catalog, Attack, Creature};
use crate::{
    fluid::{Box2, Kind, Particle, LIMIT},
    terrain::{Page, CH, CW},
    world::{Tool, World},
    *,
};
use std::collections::HashMap;
use Species::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Species {
    Tick,
    Ox,
    Wing,
    Eye,
    Spitter,
    Wisp,
    Puff,
    Drake,
}
pub const NAMES: [&str; 8] = [
    "Pit tick",
    "Crag ox",
    "Razorwing",
    "Cinder eye",
    "Spitcap",
    "Frost wisp",
    "Puffball",
    "Cinder drake",
];
// Blood and flesh use the particle tag to retain their species through chunk saves.
pub const TISSUE_COLORS: [(u32, u32); 8] = [
    (0xd21c38, 0xff7966),
    (0xa6122b, 0xe96260),
    (0x9f37ce, 0xf58bdf),
    (0xfa660e, 0xffbc57),
    (0x78b91b, 0xd1ed72),
    (0x36bfea, 0xc5faff),
    (0x9a40c1, 0xffabe4),
    (0xff551d, 0xffb256),
];
impl Species {
    pub const ALL: [Self; 8] = [Tick, Ox, Wing, Eye, Spitter, Wisp, Puff, Drake];
    pub fn half(self) -> V {
        match self {
            Tick => v(3., 2.),
            Ox => v(8., 6.),
            Wing => v(4., 3.),
            Eye => v(5., 5.),
            Spitter => v(5., 4.),
            Wisp => v(4., 4.),
            Puff => v(5., 5.),
            Drake => v(8., 5.),
        }
    }
    pub fn health(self) -> i32 {
        catalog().original(self).health
    }
    #[cfg(test)]
    fn flies(self) -> bool {
        catalog().original(self).flies
    }
}

#[derive(
    Clone, Copy, Default, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    #[default]
    Idle,
    Moving,
    Windup,
    Attack,
    Hurt,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Monster {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brain: Option<Instance>,
    #[serde(default)]
    pub(crate) animation: (Motion, u32),
    pub kind: Species,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    template: String,
    pub pos: V,
    pub vel: V,
    pub hp: i32,
    pub facing: f32,
    pub windup: u16,
    pub dash: u16,
    pub flash: u16,
    pub phase: f32,
    pub aim: V,
    pub alert: u16,
    home: V,
    last_seen: V,
    cooldown: u16,
    stun: u16,
    wound: u8,
    grounded: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Shot {
    pub pos: V,
    pub vel: V,
    pub material: Kind,
    life: u16,
    #[serde(default)]
    damage: Option<i32>,
    #[serde(default)]
    gravity: Option<f32>,
}
impl Shot {
    pub(crate) fn incoming(pos: V, vel: V, material: Kind, damage: i32) -> Self {
        Self {
            pos,
            vel,
            material,
            life: 120,
            damage: Some(damage),
            gravity: Some(0.),
        }
    }
}
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Wildlife {
    #[serde(skip)]
    pub events: Vec<Encounter>,
    pub mobs: Vec<Monster>,
    pub shots: Vec<Shot>,
    #[serde(with = "crate::mine::save::cell_map")]
    frozen: HashMap<Cell, Vec<Monster>>,
    pub kills: u32,
}
#[derive(Clone, Copy)]
pub enum Encounter {
    Attack(Species, V),
    Death(V),
    Splash(V),
}

fn blocked(w: &World, p: V, half: V) -> bool {
    let (x, y) = cell(p - half + V::splat(0.01));
    let (r, b) = cell(p + half - V::splat(0.01));
    (y..=b).any(|j| (x..=r).any(|i| w.at((i, j)) != AIR))
}
fn cover(w: &World, p: V) -> bool {
    w.at(cell(p)) != AIR || w.rigid.occupied(p)
}
fn visible(w: &World, p: V, q: V) -> bool {
    let n = (p.distance(q) * 1.5).ceil() as i32;
    (1..n).all(|i| !cover(w, p.lerp(q, i as f32 / n as f32)))
}

impl Monster {
    pub fn new(kind: Species, pos: V) -> Self {
        Self::spawn(catalog().original(kind), pos)
    }
    pub fn profile(&self) -> &'static Creature {
        self.profile_in(catalog())
    }
    fn profile_in<'a>(&self, defs: &'a entities::Catalog) -> &'a Creature {
        defs.get(&self.template)
            .unwrap_or_else(|| defs.original(self.kind))
    }
    pub fn spawn(def: &Creature, pos: V) -> Self {
        let kind = def.skin;
        Self {
            template: def.id.clone(),
            brain: def
                .brain
                .as_ref()
                .map(|n| Instance::new(n).expect("validated creature brain")),
            animation: (Motion::Idle, (pos.x + pos.y) as u32 % 60),
            kind,
            pos,
            home: pos,
            last_seen: pos,
            vel: V::ZERO,
            hp: def.health,
            facing: 1.,
            windup: 0,
            dash: 0,
            flash: 0,
            phase: (pos.x + pos.y) * 0.2,
            aim: V::X,
            alert: 0,
            cooldown: 20,
            stun: 0,
            wound: 0,
            grounded: false,
        }
    }
    pub fn contains(&self, p: V) -> bool {
        self.hp > 0 && (p - self.pos).abs().cmple(self.kind.half()).all()
    }
    fn shift(&mut self, d: V) {
        self.pos += d;
        self.home += d;
        self.last_seen += d;
    }
    pub(crate) fn hurt(&mut self, damage: i32, kick: V) {
        self.hp -= damage;
        self.wound = (1 + damage / 5).clamp(1, 8) as u8;
        self.flash = 7;
        self.vel += kick * if self.kind == Ox { 0.36 } else { 1. };
        self.windup = 0;
        self.dash = 0;
        self.stun = if self.kind == Ox { 5 } else { 13 };
        self.cooldown = self.cooldown.max(20);
    }
    fn shed(&self, w: &mut World, kind: Kind, offset: V, velocity: V) {
        if w.p.len() >= LIMIT {
            w.overflow = true;
            return;
        }
        let pos = self.pos + offset;
        if cover(w, pos) {
            return;
        }
        let mut q = Particle::new(pos, kind, w.rng.f32());
        if matches!(kind, Kind::Blood | Kind::Meat) {
            q.tag = self.kind as u8;
        }
        q.vel = self.vel.clamp_length_max(65.) * 0.5 + velocity;
        w.p.push(q);
    }
    fn bleed(&mut self, w: &mut World) {
        let h = self.kind.half();
        for _ in 0..self.wound {
            let dir = V::from_angle(-0.25 - w.rng.f32() * 2.64);
            let edge = dir / dir.abs().max_element() * (h + V::splat(0.75));
            let velocity = dir * (15. + w.rng.f32() * 25.);
            self.shed(w, Kind::Blood, edge, velocity);
        }
        self.wound = 0;
    }
    fn remains(&self, w: &mut World, profile: &Creature) {
        // Fill the body once at particle spacing. Nearby bits of tissue leave
        // together, while the outer layer sprays out in separate droplets.
        let h = self.kind.half();
        let (cols, rows) = cell((h * (2. / 1.1)).round());
        for y in 0..rows {
            for x in 0..cols {
                let offset = (center((x, y)) - xy((cols, rows)) * 0.5) * 1.1;
                let radius = (offset / h).length_squared();
                if radius > 1. {
                    continue;
                }
                if radius < 0.36 + w.rng.f32() * 0.34 {
                    let clump = (offset / 2.5).round();
                    let vel = clump * 9. - V::Y * 12.;
                    self.shed(w, Kind::Meat, offset, vel);
                } else {
                    let dir =
                        V::from_angle(w.rng.f32() * 1.8 - 0.9).rotate(offset.normalize_or_zero());
                    let vel = dir * (8. + w.rng.f32() * 48.) - V::Y * 18.;
                    self.shed(w, Kind::Blood, offset, vel);
                }
            }
        }
        if let Some(residue) = profile.residue {
            if profile.burst > 0 {
                for i in 0..profile.burst {
                    let dir = V::from_angle(i as f32 * 2.4);
                    self.shed(
                        w,
                        residue,
                        dir * 5.,
                        dir * (18. + (i % 6) as f32 * 5.) - V::Y * 14.,
                    );
                }
            } else {
                for i in -2..=2 {
                    w.add(self.pos + v(i as f32, -h.y), residue)
                }
            }
        }
    }
    fn animate(&mut self, profile: &Creature) {
        let next = if self.flash > 0 {
            Motion::Hurt
        } else if self.windup > 0 {
            Motion::Windup
        } else if self.dash > 0 || self.cooldown > profile.cooldown - 9 {
            Motion::Attack
        } else if self.vel.length_squared() > 9. {
            Motion::Moving
        } else {
            Motion::Idle
        };
        if self.animation.0 == next {
            self.animation.1 = self.animation.1.wrapping_add(1);
        } else {
            self.animation = (next, 0);
        }
    }
    fn attack(&mut self, shots: &mut Vec<Shot>, profile: &Creature) {
        self.cooldown = profile.cooldown;
        match profile.attack {
            Attack::Dash {
                speed,
                ticks,
                lift,
                aimed,
                ..
            } => {
                self.vel = if aimed {
                    self.aim * speed
                } else {
                    V::X * self.facing * speed
                };
                self.vel.y -= lift;
                self.dash = ticks;
            }
            Attack::Volley {
                speed,
                material,
                gravity,
                count,
                spread,
                lifetime,
                recoil,
            } => {
                let diff = self.last_seen - self.pos;
                let time = (diff.length() / speed).clamp(0.28, 1.);
                let vel = if gravity > 0. {
                    diff / time - v(0., gravity * 0.5 * time)
                } else {
                    self.aim * speed
                };
                for i in 0..count {
                    let angle = (i as f32 - (count - 1) as f32 * 0.5) * spread;
                    shots.push(Shot {
                        pos: self.pos,
                        vel: V::from_angle(angle).rotate(vel),
                        material,
                        life: lifetime,
                        gravity: Some(gravity),
                        damage: Some(profile.damage),
                    });
                }
                if recoil > 0. {
                    self.vel = v(-self.facing * 26., -recoil);
                    self.stun = 12;
                }
            }
        }
    }
    fn move_body(&mut self, w: &mut World, profile: &Creature) {
        let half = self.kind.half();
        if !profile.flies {
            self.vel.y = (self.vel.y + 1.8).min(87.)
        }
        let wall = |p: V| blocked(w, p, half) || w.rigid.occupied(p + v(half.x * self.facing, 0.));
        let mut crash = None;
        for _ in 0..2 {
            let p = self.pos + V::X * self.vel.x / 120.;
            if !wall(p) {
                self.pos = p
            } else if self.grounded && !profile.flies && !wall(p - 2. * V::Y) {
                self.pos = p - 2. * V::Y
            } else {
                if matches!(profile.attack, Attack::Dash { smash: true, .. }) && self.dash > 0 {
                    crash = Some(p + V::X * half.x * self.facing);
                    self.stun = 33
                }
                self.vel.x = 0.;
                self.dash = 0;
            }
            let p = self.pos + V::Y * self.vel.y / 120.;
            if blocked(w, p, half) {
                self.vel.y = 0.;
                if profile.flies {
                    self.dash = 0
                }
            } else {
                self.pos = p
            }
        }
        self.grounded = blocked(w, self.pos + V::Y * 0.9, half);
        if let Some(p) = crash {
            if (-5..=5).any(|dy| timber(w.at(cell(p + v(0., dy as f32))))) {
                w.cut(p, 6., Tool::Chisel)
            }
        }
    }
    fn update(
        &mut self,
        w: &mut World,
        player: V,
        shots: &mut Vec<Shot>,
        events: &mut Vec<Encounter>,
        defs: &entities::Catalog,
    ) -> Option<(i32, V)> {
        let d = player - self.pos;
        let distance = d.length();
        self.phase += 0.09;
        self.flash = self.flash.saturating_sub(1);
        self.cooldown = self.cooldown.saturating_sub(1);
        self.stun = self.stun.saturating_sub(1);
        self.alert = self.alert.saturating_sub(1);
        let profile = self.profile_in(defs);
        let sees = distance
            < if self.alert > 0 {
                profile.sight.max(101.)
            } else {
                profile.sight
            }
            && visible(w, self.pos, player);
        if sees {
            self.alert = 130;
            if self.windup == 0 {
                self.last_seen = player
            }
        }
        let chasing = self.alert > 0;
        let goal = if chasing { self.last_seen } else { self.home };
        let reach = !matches!(profile.attack, Attack::Dash { smash: true, .. }) || d.y.abs() < 10.;
        let ready = sees
            && distance < profile.range
            && reach
            && self.cooldown == 0
            && (self.grounded || profile.flies)
            && self.stun == 0
            && self.windup == 0
            && self.dash == 0;
        // Older worlds have no stored instance. Adopt the current definition on first use.
        if self.brain.is_none() {
            if let Some(name) = &profile.brain {
                self.brain = Instance::new(name).ok();
            }
        }
        let mut steer = None;
        let mut attack = true;
        if let Some(brain) = &mut self.brain {
            let signals = Signals {
                delta: goal - self.pos,
                health: self.hp,
                grounded: self.grounded,
                visible: sees,
                ready,
                tick: w.tick,
                ..Signals::default()
            };
            let actions = defs.rules.director.run(Role::Creature, brain, signals);
            // A faulty brain falls back to normal steering and attacks.
            attack = brain.fault.is_some();
            for action in actions {
                match action {
                    Effect::Steer(vel) => steer = Some(vel),
                    Effect::Attack => attack = true,
                    Effect::Emit(kind, n, offset, vel) => script::spray(
                        w,
                        solids::Pose {
                            pos: self.pos,
                            ..Default::default()
                        },
                        kind,
                        n,
                        offset,
                        vel,
                    ),
                    _ => unreachable!("unsupported creature command"),
                }
            }
        }
        if self.stun > 0 {
            self.vel.x *= 0.94;
        } else if self.windup > 0 {
            self.vel.x *= 0.68;
            if profile.flies {
                self.vel.y *= 0.68
            }
            self.windup -= 1;
            if self.windup == 0 {
                self.attack(shots, profile);
                events.push(Encounter::Attack(self.kind, self.pos));
            }
        } else if self.dash == 0 {
            if (goal.x - self.pos.x).abs() > 0.5 {
                self.facing = (goal.x - self.pos.x).signum()
            }
            if ready && attack {
                self.windup = profile.windup;
                self.aim = d.normalize_or_zero();
            }
            if let Some(desired) = steer {
                if profile.flies {
                    self.vel = self.vel.lerp(desired.clamp_length_max(profile.speed), 0.2);
                } else {
                    self.vel.x +=
                        (desired.x.clamp(-profile.speed, profile.speed) - self.vel.x) * 0.3;
                    if self.grounded && desired.y < 0. {
                        self.vel.y = desired.y.max(-70.);
                    }
                }
            } else if profile.flies {
                let offset = if !chasing {
                    v(5. * self.phase.cos(), 3. * self.phase.sin())
                } else if profile.ranged() {
                    v(-self.facing * 42., -14. + self.phase.sin() * 11.)
                } else {
                    v(-self.facing * 12., -9.)
                };
                let mut desired = (goal + offset - self.pos) * 2.;
                if chasing && !sees {
                    desired = goal - self.pos
                }
                desired = desired.clamp_length_max(profile.speed);
                if blocked(w, self.pos + desired * 0.2, self.kind.half()) {
                    for dir in [-V::Y, V::Y, V::X * self.facing] {
                        if !blocked(w, self.pos + dir * 5., self.kind.half()) {
                            desired = dir * 26.;
                            break;
                        }
                    }
                }
                self.vel = self.vel.lerp(desired, 0.12);
            } else {
                let stride = if chasing { profile.speed } else { 7. };
                let mut dx = if chasing {
                    goal.x - self.pos.x
                } else {
                    goal.x - self.pos.x + 11. * (self.phase * 0.32).sin()
                };
                if profile.ranged() && sees && distance < (profile.range * 0.8).min(54.) {
                    dx = if distance < 22. {
                        -self.facing * 10.
                    } else {
                        0.
                    }
                }
                if dx.abs() > 1. {
                    let half = self.kind.half();
                    let ahead = self.pos + v(dx.signum() * (half.x + 2.), half.y);
                    if !chasing && !(0..5).any(|y| w.at(cell(ahead + V::Y * y as f32)) != AIR) {
                        dx = 0.
                    }
                    if chasing
                        && self.grounded
                        && blocked(w, self.pos + V::X * dx.signum() * 2., half)
                    {
                        self.vel.y = -38.
                    }
                }
                self.vel.x += (dx.clamp(-1., 1.) * stride - self.vel.x) * 0.23;
            }
        }
        self.move_body(w, profile);
        if self.dash > 0 {
            self.dash -= 1;
            if (self.pos - player)
                .abs()
                .cmple(self.kind.half() + v(3., 5.))
                .all()
                && visible(w, self.pos, player)
            {
                self.dash = 0;
                self.vel = v(-self.facing * 25., -21.);
                self.stun = 13;
                if matches!(profile.attack, Attack::Dash { die: true, .. }) {
                    self.hp = 0;
                }
                return Some((profile.damage, v(self.facing * 54., -28.)));
            }
        }
        None
    }
}
impl Wildlife {
    pub(crate) fn missing_brain(&self) -> Option<&str> {
        self.mobs
            .iter()
            .chain(self.frozen.values().flatten())
            .filter_map(|m| m.brain.as_ref())
            .find(|s| !catalog().rules.director.contains(&s.name))
            .map(|s| s.name.as_str())
    }
    pub(crate) fn known_creatures(&self) -> bool {
        self.mobs
            .iter()
            .chain(self.frozen.values().flatten())
            .all(|m| {
                m.template.is_empty()
                    || catalog().get(&m.template).is_some_and(|c| c.skin == m.kind)
            })
    }
    pub(crate) fn valid(&self) -> bool {
        let valid_mob = |m: &Monster| {
            (1..=1000).contains(&m.hp)
                && m.brain.as_ref().is_none_or(Instance::valid)
                && [m.pos, m.home, m.last_seen]
                    .iter()
                    .all(|p| p.abs().max_element() <= 20_000_000. && p.is_finite())
                && m.vel.length() < 10000.
                && m.aim.length() < 10000.
                && m.facing.abs() <= 1.
                && m.phase.is_finite()
        };
        self.mobs.iter().all(valid_mob)
            && self.frozen.iter().all(|(&k, mobs)| {
                mobs.iter()
                    .all(|m| valid_mob(m) && cell(m.pos / xy((CW, CH))) == k)
            })
            && self.shots.iter().all(|s| {
                s.life > 0
                    && s.life <= 600
                    && s.damage.is_none_or(|n| (0..=100).contains(&n))
                    && s.gravity.is_none_or(|g| (0.0..=200.).contains(&g))
                    && point_in(s.pos, xy(mine::SIZE))
                    && s.vel.length() < 10000.
            })
            && self.kills < u32::MAX
    }
    pub fn shift(&mut self, old: V, next: V, size: V, keys: &std::collections::HashSet<Cell>) {
        let delta = old - next;
        let mut active = vec![];
        for mut m in self.mobs.drain(..) {
            if point_in(m.pos + delta, size) {
                m.shift(delta);
                active.push(m)
            } else {
                m.shift(old);
                self.frozen
                    .entry(cell(m.pos / xy((CW, CH))))
                    .or_default()
                    .push(m)
            }
        }
        self.mobs = active;
        for &k in keys {
            if let Some(mut sleeping) = self.frozen.remove(&k) {
                for m in &mut sleeping {
                    m.shift(-next);
                }
                self.mobs.append(&mut sleeping)
            }
        }
        self.shots.retain_mut(|s| {
            s.pos += delta;
            point_in(s.pos, size)
        });
    }
    pub fn populate(&mut self, seed: u32, key: Cell, page: &Page, offset: V) {
        self.populate_with(worldgen::active(), seed, key, page, offset);
    }
    pub(crate) fn populate_with(
        &mut self,
        map: &worldgen::Map,
        seed: u32,
        key: Cell,
        page: &Page,
        offset: V,
    ) {
        let base = xy((key.0 * CW, key.1 * CH));
        let mut fixed = false;
        for biome in &map.biomes {
            for &(index, offset_from_site) in &biome.encounters {
                let p = biome.site + xy(offset_from_site) - base;
                if point_in(p, xy((CW, CH))) {
                    self.mobs
                        .push(Monster::spawn(&catalog().creatures[index], p + offset));
                    fixed = true;
                }
            }
        }
        if fixed {
            return;
        }
        if (0..=4).contains(&key.0) && (0..=1).contains(&key.1) {
            return;
        }
        let mut rng = fastrand::Rng::with_seed(
            ((key.0 as u32 as u64) << 32 | key.1 as u32 as u64)
                ^ (seed as u64).wrapping_mul(0x84d6b95baf54ae17),
        );
        if base.y < (map.ground - 95) as f32 {
            return;
        }
        let biome = map.at(base.y as i32 + CH / 2);
        let roll = rng.usize(0..10);
        let Some(profile) = (match &biome.creatures {
            Some(ids) => ids.get(roll).map(|&i| &catalog().creatures[i]),
            None => catalog().pick(biome.style, roll),
        }) else {
            return;
        };
        let kind = profile.skin;
        let mut mask = page.cells.clone();
        for q in &page.p {
            let (x, y) = cell(q.p);
            mask[(y * CW + x) as usize] = ROCK
        }
        let (a, b) = cell(kind.half());
        for _ in 0..12 {
            let x = rng.i32(a + 2..CW - a - 2);
            for y in (b + 4..CH - b - 1).rev() {
                if !profile.flies && page.cells[((y + b) * CW + x) as usize] == AIR {
                    continue;
                }
                let pad = if profile.flies { 4 } else { 0 };
                if (y - b - 2..y + b + pad).all(|j| {
                    j < CH && (x - a - 1..=x + a).all(|i| mask[(j * CW + i) as usize] == AIR)
                }) {
                    let at = base + xy((x, y));
                    if map.biomes.iter().any(|r| r.site.distance(at) < 81.) {
                        continue;
                    }
                    self.mobs.push(Monster::spawn(profile, offset + xy((x, y))));
                    return;
                }
            }
        }
    }
    pub fn kick(&mut self, p: V, dir: V) -> bool {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.contains(p)) {
            m.hurt(18, dir * 82.);
            return true;
        }
        false
    }
    pub fn colliders(&self, w: &mut World) {
        w.actors.clear();
        for m in &self.mobs {
            if m.hp <= 0 {
                continue;
            }
            let half = m.kind.half();
            let mut x = -half.x;
            while x < half.x {
                let a = (half.x - x).min(5.);
                let mut y = -half.y;
                while y < half.y {
                    let b = (half.y - y).min(5.);
                    let size = v(a, b) * 0.5;
                    let mut rect = Box2::fixed(m.pos + v(x, y) + size, size);
                    rect.vel = m.vel;
                    w.actors.push(rect);
                    y += b
                }
                x += a
            }
        }
    }
    pub fn tick(&mut self, w: &mut World, player: V) -> Option<(i32, V)> {
        self.tick_with(w, player, catalog())
    }
    pub(crate) fn tick_with(
        &mut self,
        w: &mut World,
        player: V,
        defs: &entities::Catalog,
    ) -> Option<(i32, V)> {
        self.events.clear();
        let mut hit = None;
        for (p, r) in w.shockwaves.drain(..) {
            for m in &mut self.mobs {
                let d = m.pos - p;
                let dist = (d.abs() - m.kind.half()).max(V::ZERO).length();
                if dist < r + 1. {
                    m.hurt(
                        ((r + 1. - dist) * 3.4).ceil() as i32,
                        d.normalize_or_zero() * 49. - v(0., 12.),
                    )
                }
            }
        }
        for m in &mut self.mobs {
            if m.hp <= 0 {
                continue;
            }
            let profile = m.profile_in(defs);
            if profile.hit_heat > 0
                && w.tick.is_multiple_of(12)
                && w.p.iter().any(|q| {
                    q.kind.hot()
                        && (q.p - m.pos)
                            .abs()
                            .cmple(m.kind.half() + V::splat(1.5))
                            .all()
                })
            {
                m.hp -= profile.hit_heat;
                m.wound = 1;
                m.flash = 4;
            }
            if m.flash == 0 {
                for &h in w.rigid.parts.keys() {
                    let s = w.rigid.pose(h);
                    if s.vel.length_squared() > 34. * 34.
                        && s.pos.distance(m.pos) < m.kind.half().max_element() + 5.
                    {
                        m.hurt(24, s.vel * 0.7);
                        break;
                    }
                }
            }
            if m.hp > 0 {
                if m.wound > 0 {
                    m.bleed(w);
                }
                if let Some(strike) = m.update(w, player, &mut self.shots, &mut self.events, defs) {
                    hit = Some(strike)
                }
                m.animate(profile);
            }
        }
        self.shots.retain_mut(|s| {
            s.life -= 1;
            if s.life == 0 {
                return false;
            }
            s.vel.y += s
                .gravity
                .unwrap_or(if matches!(s.material, Kind::Etch | Kind::Burning) {
                    96.
                } else {
                    0.
                })
                / 60.;
            let n = (s.vel.length() / 30.).ceil().max(1.) as usize;
            for _ in 0..n {
                s.pos += s.vel / (60. * n as f32);
                if !point_in(s.pos, xy(w.size)) {
                    return false;
                }
                if let Some(q) = w.p.iter_mut().find(|q| {
                    (q.kind == Kind::Water
                        || s.material.hot() && matches!(q.kind, Kind::Blood | Kind::Brine))
                        && q.p.distance_squared(s.pos) < 1.2 * 1.2
                }) {
                    self.events.push(Encounter::Splash(s.pos));
                    if s.material == Kind::Frost {
                        *q = Particle::new(q.p, Kind::Snow, w.rng.f32());
                        w.add(s.pos, Kind::Frost);
                    } else if s.material.hot() {
                        *q = Particle::new(q.p, Kind::Steam, w.rng.f32());
                    } else if s.material != Kind::Etch {
                        w.add(s.pos, s.material);
                    }
                    return false;
                }
                let stopped = cover(w, s.pos);
                if !stopped && (player - s.pos).abs().cmple(v(3., 5.)).all() {
                    let damage = match s.material {
                        Kind::Etch => 13,
                        Kind::Frost => 10,
                        Kind::Burning => 20,
                        _ => 16,
                    };
                    hit = Some((s.damage.unwrap_or(damage), s.vel * 0.35));
                    return false;
                }
                if stopped {
                    let p = s.pos - s.vel.normalize_or_zero();
                    for i in -2..=2 {
                        w.add(p + v(i as f32 * 0.4, 0.), s.material)
                    }
                    return false;
                }
            }
            true
        });
        self.mobs.retain(|m| {
            if m.hp > 0 {
                return true;
            }
            self.kills += 1;
            self.events.push(Encounter::Death(m.pos));
            m.remains(w, m.profile_in(defs));
            false
        });
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mine::{Input, Mine, HOME, START};
    fn arena(kind: Species) -> Mine {
        let mut g = Mine::new(37);
        g.world = World::with_options(crate::mine::SIZE, 37, crate::mine::TERRAIN_OPTIONS);
        let floor = g.pos - g.origin;
        g.world.rect(0, floor.y as i32, g.world.size.0, 5, ROCK);
        g.world.rebuild();
        g.wildlife = Wildlife::default();
        let dx = if kind == Tick { 20. } else { 38. };
        let height = if kind.flies() { 20. } else { kind.half().y };
        g.wildlife
            .mobs
            .push(Monster::new(kind, floor + v(dx, -height)));
        g
    }
    #[test]
    fn animation_tracks_combat_and_loads_pre_animation_saves() {
        let mut m = Monster::new(Eye, V::ZERO);
        for state in [
            Motion::Idle,
            Motion::Moving,
            Motion::Windup,
            Motion::Attack,
            Motion::Hurt,
        ] {
            match state {
                Motion::Idle => {}
                Motion::Moving => m.vel.x = 20.,
                Motion::Windup => m.windup = 4,
                Motion::Attack => {
                    m.windup = 0;
                    m.attack(&mut Vec::new(), m.profile());
                }
                Motion::Hurt => m.hurt(1, V::ZERO),
            }
            m.animate(m.profile());
            assert_eq!(m.animation.0, state);
            let t = m.animation.1;
            m.animate(m.profile());
            assert_eq!(m.animation, (state, t + 1));
        }
        let mut data = serde_json::to_value(&m).unwrap();
        assert_eq!(
            serde_json::from_value::<Monster>(data.clone())
                .unwrap()
                .animation,
            m.animation
        );
        data.as_object_mut().unwrap().remove("animation");
        data.as_object_mut().unwrap().remove("template");
        let old = serde_json::from_value::<Monster>(data).unwrap();
        assert_eq!(old.animation, (Motion::Idle, 0));
        assert_eq!(old.profile().id, "Eye");
    }
    #[test]
    fn variants_use_their_own_attacks_and_residue() {
        let mut shots = Vec::new();
        let pos = v(30., 30.);
        let mut seeder = Monster::spawn(catalog().pick(regions::Region::Bloom, 4).unwrap(), pos);
        seeder.last_seen = pos + v(44., 0.);
        seeder.attack(&mut shots, seeder.profile());
        assert_eq!(seeder.cooldown, 145);
        assert_eq!(shots.len(), 5);
        assert!(shots
            .iter()
            .all(|s| s.material == Kind::Spore && s.damage == Some(8) && s.gravity == Some(45.)));
        assert!(shots.windows(2).all(|s| s[0].vel.y < s[1].vel.y));
        let mut ram = Monster::spawn(catalog().pick(regions::Region::Rime, 4).unwrap(), pos);
        ram.attack(&mut shots, ram.profile());
        assert_eq!(ram.vel, v(95., -13.));
        assert_eq!(ram.dash, 34);
        let mut w = World::new((64, 64), 37);
        ram.remains(&mut w, ram.profile());
        assert_eq!(w.p.iter().filter(|q| q.kind == Kind::Frost).count(), 30);
    }
    #[test]
    fn scripted_hunters_respect_cover_and_normal_attack_timing() {
        for name in ["Seeder", "RimeRam"] {
            let def = catalog().get(name).unwrap();
            let mut w = World::new((120, 90), 37);
            w.rect(0, 60, 120, 30, ROCK);
            w.rect(55, 0, 4, 60, ROCK);
            let mut m = Monster::spawn(def, v(40., 60. - def.skin.half().y));
            m.grounded = true;
            m.cooldown = 0;
            let player = v(75., 55.);
            let mut shots = vec![];
            let mut events = vec![];
            m.update(&mut w, player, &mut shots, &mut events, catalog());
            assert_eq!(m.windup, 0);
            w.rect(55, 0, 4, 60, AIR);
            m.update(&mut w, player, &mut shots, &mut events, catalog());
            assert_eq!(m.windup, def.windup);
            assert!(events.is_empty());
            if name == "RimeRam" {
                assert!(w.p.iter().any(|q| q.kind == Kind::Frost));
            }
            for _ in 0..def.windup {
                m.update(&mut w, player, &mut shots, &mut events, catalog());
            }
            assert_eq!(events.len(), 1);
            assert_eq!(m.cooldown, def.cooldown);
            if name == "Seeder" {
                assert_eq!(shots.len(), 5);
            } else {
                assert!(m.dash > 0);
            }
            assert!(m.brain.as_ref().unwrap().fault.is_none());
        }
    }
    #[test]
    fn all_attack_patterns() {
        for kind in [Tick, Ox, Wing, Eye, Spitter, Wisp, Puff, Drake] {
            let mut g = arena(kind);
            let mut warned = false;
            let mut projectile = false;
            for _ in 0..210 {
                g.advance(Input::default());
                warned |= g.wildlife.mobs.first().is_some_and(|m| m.windup > 0);
                projectile |= !g.wildlife.shots.is_empty();
                if g.health < 100 {
                    break;
                }
            }
            assert!(
                warned && g.health < 100,
                "{kind:?} failed: {:?}",
                g.wildlife.mobs
            );
            assert_eq!(projectile, matches!(kind, Eye | Spitter | Wisp | Drake));
            let health = g.health;
            for _ in 0..10 {
                g.advance(Input::default());
            }
            assert_eq!(g.health, health)
        }
    }
    #[test]
    fn cover_and_revival() {
        let mut g = arena(Eye);
        let (x, y) = cell(g.pos - g.origin);
        g.world.rect(x + 16, y - 116, 3, 116, ROCK);
        g.world.rebuild();
        for _ in 0..180 {
            g.advance(Input::default());
            assert!(g.wildlife.shots.is_empty())
        }
        assert_eq!(g.health, 100);
        g.world.rect(x + 16, y - 116, 3, 116, AIR);
        g.world.rebuild();
        g.health = 1;
        for _ in 0..240 {
            g.advance(Input::default());
        }
        assert_eq!(g.health, 0);
        let t = g.world.tick;
        g.advance(Input::default());
        assert_eq!(g.world.tick, t);
        g.home();
        assert_eq!(g.health, 100);
        assert_eq!(g.pos, START);
    }
    #[test]
    fn kick_shoot_and_reload() {
        let mut g = arena(Tick);
        g.wildlife.mobs[0].pos = g.pos - g.origin + v(10., -2.);
        assert!(g.kick(v(154., 94.)));
        let hp = g.wildlife.mobs[0].hp;
        assert!(hp > 0 && hp < Tick.health());
        assert!(g.shift((90, 90)) && g.shift(HOME));
        assert_eq!(g.wildlife.mobs.len(), 1);
        assert_eq!(g.wildlife.mobs[0].hp, hp);
        g.shoot(v(165., 94.));
        g.advance(Input::default());
        assert_eq!(g.wildlife.kills, 1);
        assert!(g.shift((90, 90)) && g.shift(HOME));
        assert!(g.wildlife.mobs.is_empty());
    }
    #[test]
    fn wounds_and_species_remains() {
        let mut g = arena(Ox);
        let mut canvas = crate::view::Canvas::new((480, 100));
        let floor = (g.pos - g.origin).y;
        let offset = v(0., floor - 76.);
        g.wildlife.mobs[0].hurt(18, V::X * 30.);
        g.advance(Input::default());
        assert!(!g.world.p.is_empty());
        assert!(g
            .world
            .p
            .iter()
            .all(|q| q.kind == Kind::Blood && q.vel.length() > 0.));
        g.world.p.clear();
        g.wildlife.mobs.clear();
        let species = [Tick, Ox, Wing, Eye, Spitter];
        for (i, kind) in species.into_iter().enumerate() {
            let mut m = Monster::new(kind, v(45. + i as f32 * 94., floor - 20.));
            m.hurt(200, V::ZERO);
            g.wildlife.mobs.push(m);
        }
        g.advance(Input::default());
        assert_eq!(g.wildlife.kills, 5);
        let count = |w: &World, kind, species: Species| {
            w.p.iter()
                .filter(|q| q.kind == kind && q.tag == species as u8)
                .count()
        };
        assert!(count(&g.world, Kind::Meat, Ox) > count(&g.world, Kind::Meat, Tick));
        for stage in 0..2 {
            if stage == 1 {
                assert!(g.shift((90, 90)) && g.shift(HOME));
            }
            canvas.render(&g.world, cell(offset), (0, 0), None);
            for kind in species {
                for (material, label) in [(Kind::Blood, "Blood"), (Kind::Meat, "Meat")] {
                    assert!(
                        g.world.p.iter().any(|q| q.kind == material
                            && q.tag == kind as u8
                            && canvas.inspect(cell(q.p - offset)).0 == label),
                        "{kind:?} {label}"
                    );
                }
            }
        }
        for _ in 0..120 {
            g.advance(Input::default());
        }
        for material in [Kind::Blood, Kind::Meat] {
            assert!(count(&g.world, material, Ox) > 0);
            assert!(g
                .world
                .p
                .iter()
                .filter(|q| q.kind == material && q.tag == Ox as u8)
                .all(|q| q.p.y > floor - 20. && q.p.y < floor));
        }
    }
    #[test]
    fn heat_converts_remains_and_clears_species() {
        let mut w = World::new((40, 40), 37);
        for (material, x) in [(Kind::Blood, 10.), (Kind::Meat, 30.)] {
            let mut q = Particle::new(v(x, 20.), material, 0.);
            q.tag = Wing as u8;
            q.exposure = if material == Kind::Blood {
                0.749
            } else {
                1.399
            };
            w.p.push(q);
            w.add(v(x + 1., 20.), Kind::Lava);
        }
        w.advance(None);
        assert_eq!(w.p[0].kind, Kind::Steam);
        assert_eq!(w.p[2].kind, Kind::Smoke);
        assert!(w.p.iter().all(|q| q.tag == 0));
    }
    #[test]
    fn projectiles_affect_materials() {
        for acid in [false, true] {
            let mut g = arena(Tick);
            g.wildlife.mobs.clear();
            g.wildlife.shots.push(Shot {
                pos: g.pos - g.origin + v(46., -5.),
                vel: v(0., 90.),
                material: if acid { Kind::Etch } else { Kind::Fire },
                life: 60,
                damage: None,
                gravity: None,
            });
            for _ in 0..6 {
                g.advance(Input::default());
            }
            assert!(g.wildlife.shots.is_empty());
            let kind = if acid { Kind::Etch } else { Kind::Fire };
            assert!(g.world.p.iter().any(|q| q.kind == kind));
        }
    }
    #[test]
    fn seeder_volley_deposits_spores_in_water() {
        let mut w = World::new((80, 60), 37);
        let mut wildlife = Wildlife::default();
        let p = v(20., 20.);
        w.add(p, Kind::Water);
        let mut seeder = Monster::spawn(catalog().get("Seeder").unwrap(), p - V::X);
        seeder.last_seen = p + V::X * 40.;
        seeder.attack(&mut wildlife.shots, seeder.profile());
        wildlife.tick(&mut w, v(74., 54.));
        assert!(wildlife.shots.is_empty());
        assert_eq!(w.p.iter().filter(|q| q.kind == Kind::Spore).count(), 5);
    }
    #[test]
    fn water_stops_both_shots_and_blood_extinguishes_fire() {
        for (fluid, acid) in [
            (Kind::Water, false),
            (Kind::Water, true),
            (Kind::Blood, false),
        ] {
            let mut g = arena(Tick);
            g.wildlife.mobs.clear();
            g.world.add(v(270., 210.), fluid);
            g.wildlife.shots.push(Shot {
                pos: v(270., 209.),
                vel: v(0., 60.),
                material: if acid { Kind::Etch } else { Kind::Fire },
                life: 60,
                damage: None,
                gravity: None,
            });
            g.advance(Input::default());
            assert!(g.wildlife.shots.is_empty());
            assert_eq!(g.world.p.len(), 1);
            assert_eq!(
                g.world.p[0].kind,
                if acid { Kind::Water } else { Kind::Steam }
            );
        }
    }
    #[test]
    fn landing_is_quiet() {
        let mut g = Mine::new(37);
        for _ in 0..360 {
            g.advance(Input::default());
        }
        assert_eq!(g.health, 100);
        assert!(g
            .wildlife
            .mobs
            .iter()
            .all(|m| !blocked(&g.world, m.pos, m.kind.half())));
    }
}
