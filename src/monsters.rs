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
    fn recovery(self) -> u16 {
        match self {
            Tick => 54,
            Ox => 102,
            Wing => 78,
            Eye => 96,
            Spitter => 126,
            Wisp => 118,
            Puff => 68,
            Drake => 140,
        }
    }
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
        [20, 105, 27, 55, 43, 36, 24, 85][self as usize]
    }
    fn flies(self) -> bool {
        matches!(self, Wing | Eye | Wisp)
    }
    fn range(self) -> f32 {
        [23., 49., 41., 80., 67., 78., 29., 68.][self as usize]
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
    #[serde(default)]
    pub(crate) animation: (Motion, u32),
    pub kind: Species,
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
        Self {
            animation: (Motion::Idle, (pos.x + pos.y) as u32 % 60),
            kind,
            pos,
            home: pos,
            last_seen: pos,
            vel: V::ZERO,
            hp: kind.health(),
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
    fn hurt(&mut self, damage: i32, kick: V) {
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
        q.tag = self.kind as u8;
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
    fn remains(&self, w: &mut World) {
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
        let residue = match self.kind {
            Eye => Kind::Fire,
            Spitter => Kind::Etch,
            Wisp => Kind::Frost,
            Drake => Kind::Ash,
            Puff => {
                for i in 0..30 {
                    let dir = V::from_angle(i as f32 * 2.4);
                    self.shed(
                        w,
                        Kind::Spore,
                        dir * 5.,
                        dir * (18. + (i % 6) as f32 * 5.) - V::Y * 14.,
                    );
                }
                return;
            }
            _ => return,
        };
        for i in -2..=2 {
            w.add(self.pos + v(i as f32, -h.y), residue)
        }
    }
    fn animate(&mut self) {
        let next = if self.flash > 0 {
            Motion::Hurt
        } else if self.windup > 0 {
            Motion::Windup
        } else if self.dash > 0 || self.cooldown > self.kind.recovery() - 9 {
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
    fn attack(&mut self, shots: &mut Vec<Shot>) {
        self.cooldown = self.kind.recovery();
        match self.kind {
            Wisp | Drake => {
                let cold = self.kind == Wisp;
                let diff = self.last_seen - self.pos;
                let time = (diff.length() / 76.).clamp(0.28, 1.);
                let vel = if cold {
                    self.aim * 74.
                } else {
                    diff / time - v(0., 48. * time)
                };
                for i in -1..=1 {
                    shots.push(Shot {
                        pos: self.pos,
                        vel: V::from_angle(i as f32 * 0.22).rotate(vel),
                        material: if cold { Kind::Frost } else { Kind::Burning },
                        life: 115,
                    });
                }
                self.vel = v(-self.facing * 26., if cold { -12. } else { -33. });
                self.stun = 12;
            }
            Eye | Spitter => {
                let acid = self.kind == Spitter;
                let vel = if acid {
                    let d = self.last_seen - self.pos;
                    let time = (d.length() / 65.).clamp(0.28, 1.);
                    d / time - v(0., 48. * time)
                } else {
                    self.aim * 84.
                };
                shots.push(Shot {
                    pos: self.pos,
                    vel,
                    material: if acid { Kind::Etch } else { Kind::Fire },
                    life: 130,
                });
            }
            Puff => {
                self.vel = self.aim * 62. - v(0., 21.);
                self.dash = 36;
            }
            Tick => {
                self.vel = v(self.facing * 53., -36.);
                self.dash = 38;
            }
            Ox => {
                self.vel = v(self.facing * 80., 0.);
                self.dash = 38;
            }
            Wing => {
                self.vel = self.aim * 91.;
                self.dash = 30;
            }
        }
    }
    fn move_body(&mut self, w: &mut World) {
        let half = self.kind.half();
        if !self.kind.flies() {
            self.vel.y = (self.vel.y + 1.8).min(87.)
        }
        let wall = |p: V| blocked(w, p, half) || w.rigid.occupied(p + v(half.x * self.facing, 0.));
        let mut crash = None;
        for _ in 0..2 {
            let p = self.pos + V::X * self.vel.x / 120.;
            if !wall(p) {
                self.pos = p
            } else if self.grounded && !self.kind.flies() && !wall(p - 2. * V::Y) {
                self.pos = p - 2. * V::Y
            } else {
                if self.kind == Ox && self.dash > 0 {
                    crash = Some(p + V::X * half.x * self.facing);
                    self.stun = 33
                }
                self.vel.x = 0.;
                self.dash = 0;
            }
            let p = self.pos + V::Y * self.vel.y / 120.;
            if blocked(w, p, half) {
                self.vel.y = 0.;
                if self.kind.flies() {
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
    ) -> Option<(i32, V)> {
        let d = player - self.pos;
        let distance = d.length();
        self.phase += 0.09;
        self.flash = self.flash.saturating_sub(1);
        self.cooldown = self.cooldown.saturating_sub(1);
        self.stun = self.stun.saturating_sub(1);
        self.alert = self.alert.saturating_sub(1);
        let sees = distance
            < if self.alert > 0 {
                101.
            } else {
                match self.kind {
                    Eye => 70.,
                    Wing => 58.,
                    _ => 64.,
                }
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
        if self.stun > 0 {
            self.vel.x *= 0.94;
        } else if self.windup > 0 {
            self.vel.x *= 0.68;
            if self.kind.flies() {
                self.vel.y *= 0.68
            }
            self.windup -= 1;
            if self.windup == 0 {
                self.attack(shots);
                events.push(Encounter::Attack(self.kind, self.pos));
            }
        } else if self.dash == 0 {
            if (goal.x - self.pos.x).abs() > 0.5 {
                self.facing = (goal.x - self.pos.x).signum()
            }
            let reach = if self.kind == Ox {
                d.y.abs() < 10.
            } else {
                true
            };
            if sees
                && distance < self.kind.range()
                && reach
                && self.cooldown == 0
                && (self.grounded || self.kind.flies())
            {
                self.windup = match self.kind {
                    Tick => 12,
                    Ox => 32,
                    Wing => 19,
                    Eye => 28,
                    Spitter => 36,
                    Wisp => 27,
                    Puff => 18,
                    Drake => 42,
                };
                self.aim = d.normalize_or_zero();
            }
            if self.kind.flies() {
                let offset = if !chasing {
                    v(5. * self.phase.cos(), 3. * self.phase.sin())
                } else if matches!(self.kind, Eye | Wisp) {
                    v(-self.facing * 42., -14. + self.phase.sin() * 11.)
                } else {
                    v(-self.facing * 12., -9.)
                };
                let mut desired = (goal + offset - self.pos) * 2.;
                if chasing && !sees {
                    desired = goal - self.pos
                }
                desired = desired.clamp_length_max(if self.kind == Wing { 40. } else { 25. });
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
                let stride = if chasing {
                    match self.kind {
                        Ox => 19.,
                        Tick | Puff => 29.,
                        _ => 12.,
                    }
                } else {
                    7.
                };
                let mut dx = if chasing {
                    goal.x - self.pos.x
                } else {
                    goal.x - self.pos.x + 11. * (self.phase * 0.32).sin()
                };
                if matches!(self.kind, Spitter | Drake) && sees && distance < 54. {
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
        self.move_body(w);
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
                if self.kind == Puff {
                    self.hp = 0;
                }
                return Some((
                    match self.kind {
                        Ox => 30,
                        Wing => 14,
                        Puff => 22,
                        _ => 10,
                    },
                    v(self.facing * 54., -28.),
                ));
            }
        }
        None
    }
}
impl Wildlife {
    pub(crate) fn valid(&self) -> bool {
        let valid_mob = |m: &Monster| {
            (1..=m.kind.health()).contains(&m.hp)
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
            && self
                .shots
                .iter()
                .all(|s| s.life > 0 && point_in(s.pos, xy(mine::SIZE)) && s.vel.length() < 10000.)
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
        let base = xy((key.0 * CW, key.1 * CH));
        for (c, kind) in [
            ((94, 94), Tick),
            ((96, 41), Wing),
            ((221, 48), Eye),
            ((277, 90), Ox),
            ((334, 92), Spitter),
            ((237, 425), Wisp),
            ((65, 820), Puff),
            ((251, 1174), Drake),
        ] {
            let p = xy(c) - base;
            if point_in(p, xy((CW, CH))) {
                self.mobs.push(Monster::new(kind, p + offset));
                return;
            }
        }
        if (0..=4).contains(&key.0) && (0..=1).contains(&key.1) {
            return;
        }
        let mut rng = fastrand::Rng::with_seed(
            ((key.0 as u32 as u64) << 32 | key.1 as u32 as u64)
                ^ (seed as u64).wrapping_mul(0x84d6b95baf54ae17),
        );
        use regions::Region;
        if base.y < (regions::GROUND - 95) as f32 {
            return;
        }
        let pool = match Region::at(base.y as i32 + CH / 2) {
            Region::Pines => [Wing, Tick, Wing, Ox, Tick, Wing],
            Region::Sump => [Tick, Tick, Wing, Eye, Ox, Spitter],
            Region::Rime => [Wisp, Ox, Wisp, Tick, Wisp, Wing],
            Region::Bloom => [Puff, Spitter, Puff, Wing, Puff, Spitter],
            Region::Caldera => [Drake, Eye, Drake, Ox, Eye, Drake],
        };
        let Some(&kind) = pool.get(rng.usize(0..10)) else {
            return;
        };
        let mut mask = page.cells.clone();
        for q in &page.p {
            let (x, y) = cell(q.p);
            mask[(y * CW + x) as usize] = ROCK
        }
        let (a, b) = cell(kind.half());
        for _ in 0..12 {
            let x = rng.i32(a + 2..CW - a - 2);
            for y in (b + 4..CH - b - 1).rev() {
                if !kind.flies() && page.cells[((y + b) * CW + x) as usize] == AIR {
                    continue;
                }
                let pad = if kind.flies() { 4 } else { 0 };
                if (y - b - 2..y + b + pad).all(|j| {
                    j < CH && (x - a - 1..=x + a).all(|i| mask[(j * CW + i) as usize] == AIR)
                }) {
                    let at = base + xy((x, y));
                    if regions::REGIONS.iter().any(|r| r.site().distance(at) < 81.) {
                        continue;
                    }
                    self.mobs.push(Monster::new(kind, offset + xy((x, y))));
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
            if m.kind != Drake
                && w.tick.is_multiple_of(12)
                && w.p.iter().any(|q| {
                    q.kind.hot()
                        && (q.p - m.pos)
                            .abs()
                            .cmple(m.kind.half() + V::splat(1.5))
                            .all()
                })
            {
                m.hp -= if m.kind == Eye { 2 } else { 8 };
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
                if let Some(strike) = m.update(w, player, &mut self.shots, &mut self.events) {
                    hit = Some(strike)
                }
                m.animate();
            }
        }
        self.shots.retain_mut(|s| {
            s.life -= 1;
            if s.life == 0 {
                return false;
            }
            if matches!(s.material, Kind::Etch | Kind::Burning) {
                s.vel.y += 96. / 60.
            }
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
                    hit = Some((damage, s.vel * 0.35));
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
            m.remains(w);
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
                    m.attack(&mut Vec::new());
                }
                Motion::Hurt => m.hurt(1, V::ZERO),
            }
            m.animate();
            assert_eq!(m.animation.0, state);
            let t = m.animation.1;
            m.animate();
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
        assert_eq!(
            serde_json::from_value::<Monster>(data).unwrap().animation,
            (Motion::Idle, 0)
        );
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
