use crate::{
    fluid::{Particle, KINDS, LIMIT},
    solids::{Piece, Pose},
    terrain::*,
    world::{Tool, World},
    *,
};
use rayon::prelude::*;
mod cache;
pub(crate) mod save;
use std::{
    collections::{HashMap, HashSet},
    io,
    sync::Arc,
};
pub(crate) const TERRAIN_OPTIONS: world::WorldOptions = world::WorldOptions {
    tile_size: Some((CW, CH)),
    bedrock: true,
    vent_smoke: true,
    player_half: Some(V::new(2.35, 4.9)),
    incendiary_blasts: true,
};
pub const GRID: Cell = (9, 9);
pub const SIZE: Cell = (CW * GRID.0, CH * GRID.1);
pub const START: V = V::new(144., 96.);
pub const HOME: Cell = (
    START.x as i32 / CW - GRID.0 / 2,
    START.y as i32 / CH - GRID.1 / 2,
);
pub const DISPLAY: Cell = (1152, 648);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Zoom {
    #[default]
    Wide,
    Medium,
    Close,
}
impl Zoom {
    pub fn step(self, change: f32) -> Self {
        use Zoom::*;
        match self {
            Wide if change > 0. => Medium,
            Medium if change > 0. => Close,
            Close if change < 0. => Medium,
            Medium if change < 0. => Wide,
            _ => self,
        }
    }
    pub const fn scale(self) -> i32 {
        match self {
            Self::Wide => 3,
            Self::Medium => 4,
            Self::Close => 6,
        }
    }
    pub const fn size(self) -> Cell {
        (DISPLAY.0 / self.scale(), DISPLAY.1 / self.scale())
    }
    pub fn pixel(self, mouse: V) -> V {
        mouse / self.scale() as f32
    }
}
pub const VIEW: Cell = Zoom::Wide.size();
pub(crate) fn keys((x, y): Cell) -> impl Iterator<Item = Cell> {
    (x..x + GRID.0).flat_map(move |i| (y..y + GRID.1).map(move |j| (i, j)))
}
fn origin((x, y): Cell) -> V {
    xy((x * CW, y * CH))
}
fn key(p: V) -> Cell {
    cell(p / xy((CW, CH)))
}
impl Page {
    fn encode(cells: &[u8], particles: &[Particle]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(cells.len() + 26 * particles.len());
        bytes.extend_from_slice(cells);
        for q in particles {
            bytes.extend([q.kind as u8, q.tag]);
            for x in [q.p.x, q.p.y, q.vel.x, q.vel.y, q.life, q.exposure] {
                bytes.extend(x.to_le_bytes())
            }
        }
        lz4_flex::compress_prepend_size(&bytes)
    }
    fn decode(bytes: &[u8], size: Cell) -> io::Result<Self> {
        Self::decode_with(bytes, size, None)
    }
    fn decode_with(
        bytes: &[u8],
        size: Cell,
        extras: Option<&[Option<fluid::Kind>]>,
    ) -> io::Result<Self> {
        let area = (size.0 * size.1) as usize;
        let raw = save::unpack(bytes, area + LIMIT * 26)?;
        if raw.len() < area
            || !(raw.len() - area).is_multiple_of(26)
            || raw[..area].iter().any(|&m| m > WALL)
        {
            return Err(save::invalid("invalid page"));
        }
        let mut p = Vec::with_capacity((raw.len() - area) / 26);
        for b in raw[area..].as_chunks::<26>().0 {
            let f = |k: usize| f32::from_le_bytes(b[k..k + 4].try_into().unwrap());
            let q = Particle {
                kind: if let Some(&k) = KINDS.get(b[0] as usize) {
                    k
                } else if let Some(map) = extras {
                    map.get(b[0] as usize - KINDS.len())
                        .ok_or_else(|| save::invalid("invalid material index"))?
                        .ok_or_else(|| {
                            io::Error::new(
                                io::ErrorKind::Unsupported,
                                "Restore the material pack used for this expedition.",
                            )
                        })?
                } else {
                    engine::materials::registry()
                        .materials()
                        .get(b[0] as usize)
                        .ok_or_else(|| save::invalid("invalid particle kind"))?
                        .kind
                },
                tag: b[1],
                p: v(f(2), f(6)),
                vel: v(f(10), f(14)),
                life: f(18),
                exposure: f(22),
            };
            if !point_in(q.p, xy(size))
                || q.tag > 7
                || !q.vel.is_finite()
                || q.vel.length() > 10000.
                || !q.life.is_finite()
                || !q.exposure.is_finite()
                || (q.kind.grain() && !(0.0..=0.1).contains(&q.life))
            {
                return Err(save::invalid("invalid particle"));
            }
            p.push(q)
        }
        Ok(Self {
            cells: raw[..area].to_vec(),
            p,
        })
    }
}
#[derive(Default, Clone, Copy)]
pub struct Input {
    pub axis: f32,
    pub lift: bool,
    pub down: bool,
    pub fly: Option<V>,
    pub aim: Option<V>,
    pub kick: Option<V>,
}
pub struct Mine {
    pub(crate) map: Arc<worldgen::Map>,
    pub world: World,
    pub powers: powers::Powers,
    pub wildlife: monsters::Wildlife,
    pub health: i32,
    pub grace: u16,
    pub hurt_flash: u8,
    pub seed: u32,
    pub pos: V,
    pub vel: V,
    pub camera: V,
    pub zoom: Zoom,
    pub origin: V,
    pub grounded: bool,
    pub hover: bool,
    pub thrust: bool,
    pub walk: f32,
    pub blocked: bool,
    /// Wall time spent streaming on the most recent profiled tick.
    pub(crate) stream_ms: f64,
    cooldown: u32,
    pub boot: Option<(V, usize, bool)>,
    /// Cosmetic tracer endpoints in world coordinates, independent of window shifts.
    pub(crate) tracer: Option<(V, V, usize)>,
    active: HashSet<Cell>,
    cache: cache::Cache,
    frozen: HashMap<Cell, Vec<(Piece, Pose)>>,
    // Heat samples use the same 4x4 grid as combustion, local to each dormant chunk.
    frozen_heat: HashMap<Cell, Vec<(Cell, f32)>>,
}
impl Mine {
    pub fn new(seed: u32) -> Self {
        let mut mine = Self::empty(seed).expect("create temporary mine");
        assert!(mine.shift(HOME));
        mine
    }
    fn empty(seed: u32) -> io::Result<Self> {
        Self::with_map(seed, worldgen::shared().clone())
    }
    fn with_map(seed: u32, map: Arc<worldgen::Map>) -> io::Result<Self> {
        Self::from_world(
            seed,
            map,
            World::with_options(SIZE, seed as u64, TERRAIN_OPTIONS),
        )
    }
    pub(crate) fn from_world(seed: u32, map: Arc<worldgen::Map>, world: World) -> io::Result<Self> {
        Ok(Self {
            map,
            wildlife: Default::default(),
            powers: Default::default(),
            health: 100,
            grace: 0,
            hurt_flash: 0,
            world,
            seed,
            pos: START,
            vel: V::ZERO,
            camera: START - v(0., 16.),
            zoom: Zoom::default(),
            origin: V::ZERO,
            grounded: false,
            hover: false,
            thrust: false,
            walk: 0.,
            blocked: false,
            stream_ms: 0.,
            cooldown: 0,
            boot: None,
            tracer: None,
            active: HashSet::new(),
            cache: cache::Cache::new()?,
            frozen: HashMap::new(),
            frozen_heat: HashMap::new(),
        })
    }
    pub fn home(&mut self) {
        self.travel(regions::Region::Sump)
    }
    pub fn travel(&mut self, region: regions::Region) {
        if let Some(biome) = self.map.style(region) {
            self.land(biome.site);
        }
    }
    pub fn visit(&mut self, biome: &worldgen::Biome) {
        self.land(biome.site);
    }
    /// Start directly at the requested point. Generating Home first would
    /// populate unrelated chunks and could fail for a work-in-progress map.
    pub(crate) fn playtest(seed: u32, map: Arc<worldgen::Map>, start: V) -> Result<Self, String> {
        let mut g = Self::with_map(seed, map).map_err(|e| e.to_string())?;
        g.land(start);
        if g.blocked {
            return Err("Cannot load the play area. Check its particle budget.".into());
        }
        if g.pos != start || g.solid(start) {
            return Err("Blocked start. Choose open space or clear the landing.".into());
        }
        Ok(g)
    }
    pub(crate) fn land(&mut self, dest: V) {
        let k = key(dest);
        self.blocked = !self.shift((k.0 - GRID.0 / 2, k.1 - GRID.1 / 2));
        if !self.blocked {
            self.health = 100;
            self.grace = 120;
            self.hurt_flash = 0;
            self.pos = dest;
            // A previous visit may have left a player-built wall at the marker.
            if self.solid(dest) {
                for radius in 1i32..=64 {
                    if let Some(p) = (-radius..=radius)
                        .flat_map(|d| [(d, -radius), (-radius, d), (radius, d), (d, radius)])
                        .map(|c| dest + xy(c))
                        .find(|&p| !self.solid(p))
                    {
                        self.pos = p;
                        break;
                    }
                }
            }
            self.boot = None;
            self.tracer = None;
            self.cooldown = 0;
            self.powers.boost_ticks = 0;
            self.powers.bolts.clear();
            self.camera = self.pos - v(0., 13.);
            self.vel = V::ZERO
        }
    }
    pub fn viewport(&self) -> V {
        self.camera.round() - xy(self.zoom.size()) * 0.5
    }
    pub fn shift(&mut self, anchor: Cell) -> bool {
        let next = origin(anchor);
        let stationary = !self.active.is_empty() && self.origin == next;
        if let Err(err) = self.cache.trim(if stationary { 1 } else { usize::MAX }) {
            eprintln!("Writing mine: {err}");
            return false;
        }
        if stationary {
            return true;
        }
        let new: HashSet<_> = keys(anchor).collect();
        let seed = self.seed;
        let cache = &self.cache;
        let map = &self.map;
        let incoming: Vec<_> = keys(anchor).filter(|k| !self.active.contains(k)).collect();
        let incoming: io::Result<Vec<_>> = incoming
            .into_par_iter()
            .map(|k| match cache.read(k)? {
                Some(bytes) => Ok((k, Page::decode(&bytes, (CW, CH))?, true)),
                None => Ok((k, generate_with(map, seed, k), false)),
            })
            .collect();
        let incoming = match incoming {
            Ok(v) => v,
            Err(err) => {
                eprintln!("Reading mine: {err}");
                return false;
            }
        };
        let w = &mut self.world;
        let mut cells = vec![0; w.cells.len()];
        let mut outgoing = HashMap::new();
        let width = SIZE.0 as usize;
        for &k in &self.active {
            let (sx, sy) = cell(origin(k) - self.origin);
            if new.contains(&k) {
                let (x, y) = cell(origin(k) - next);
                for j in 0..CH as usize {
                    let src = (sy as usize + j) * width + sx as usize;
                    let dst = (y as usize + j) * width + x as usize;
                    cells[dst..dst + CW as usize].copy_from_slice(&w.cells[src..src + CW as usize]);
                }
                continue;
            }
            let mut page = Page {
                cells: vec![0; AREA],
                p: vec![],
            };
            for j in 0..CH as usize {
                let i = (sy as usize + j) * width + sx as usize;
                page.cells[j * CW as usize..(j + 1) * CW as usize]
                    .copy_from_slice(&w.cells[i..i + CW as usize]);
            }
            outgoing.insert(k, page);
        }
        let added: usize = incoming.iter().map(|(_, page, _)| page.p.len()).sum();
        if added > LIMIT {
            return false;
        }
        let delta = self.origin - next;
        let old = key(self.origin);
        let mut particles = Vec::with_capacity((w.p.len() + added).min(LIMIT));
        let mut fresh = vec![];
        // Most particles stay inside the overlap. Only look up a chunk for
        // those leaving it. Test in the old coordinates before adding delta,
        // since translation can round a position onto the far edge.
        let lo = -delta;
        let hi = lo + xy(SIZE);
        for mut q in w.p.iter().copied() {
            if q.p.cmplt(lo).any() || q.p.cmpge(hi).any() {
                let local_key = key(q.p);
                let k = (local_key.0 + old.0, local_key.1 + old.1);
                if let Some(page) = outgoing.get_mut(&k) {
                    q.p -= origin(local_key);
                    page.p.push(q);
                    continue;
                }
            }
            q.p += delta;
            particles.push(q)
        }
        if particles.len() + added > LIMIT {
            return false;
        }
        for (k, page, saved) in incoming {
            let d = origin(k) - next;
            place(&mut cells, &page, d);
            particles.extend(page.p.iter().copied().map(|mut q| {
                q.p += d;
                q
            }));
            if !saved {
                fresh.push((k, page))
            }
        }
        self.cache.activate(&new);
        for (k, page) in outgoing {
            self.cache.insert(k, Page::encode(&page.cells, &page.p));
        }
        for q in &mut particles {
            q.p = q.p.clamp(V::ZERO, xy(SIZE) - V::splat(0.0001))
        }
        for h in w.rigid.parts.keys().copied().collect::<Vec<_>>() {
            let mut s = w.rigid.pose(h);
            if point_in(s.pos + delta, xy(SIZE)) {
                w.rigid.translate(h, s.pos + delta)
            } else {
                s.pos += self.origin;
                self.frozen.entry(key(s.pos)).or_default().push({
                    let mut part = w.rigid.suspend(h);
                    if let Some(props::Prop::Weight(Some(chain))) = &mut part.prop {
                        chain.anchor += self.origin
                    }
                    (part, s)
                })
            }
        }
        for &k in &new {
            if let Some(parts) = self.frozen.remove(&k) {
                for (mut b, mut s) in parts {
                    if let Some(props::Prop::Weight(Some(chain))) = &mut b.prop {
                        chain.anchor -= next
                    }
                    s.pos -= next;
                    w.rigid.resume(b, s);
                }
            }
        }
        for b in &mut w.blasts {
            b.0 += delta
        }
        // Only transfer heat after the incoming window has passed all checks.
        // The chunk dimensions are exact multiples of the combustion grid.
        const HX: i32 = CW / 4;
        const HY: i32 = CH / 4;
        for ((x, y), t) in std::mem::take(&mut w.heat) {
            let k = (old.0 + x / HX, old.1 + y / HY);
            if new.contains(&k) {
                w.heat.insert(
                    (x + (old.0 - anchor.0) * HX, y + (old.1 - anchor.1) * HY),
                    t,
                );
            } else {
                self.frozen_heat
                    .entry(k)
                    .or_default()
                    .push(((x % HX, y % HY), t));
            }
        }
        for &k in &new {
            if let Some(samples) = self.frozen_heat.remove(&k) {
                for ((x, y), t) in samples {
                    w.heat
                        .insert((x + (k.0 - anchor.0) * HX, y + (k.1 - anchor.1) * HY), t);
                }
            }
        }
        self.wildlife.shift(self.origin, next, xy(SIZE), &new);
        for (k, page) in fresh {
            self.wildlife
                .populate_with(map, seed, k, &page, origin(k) - next);
            props::populate_with(map, seed, k, &page, origin(k) - next, w);
        }
        w.p = particles;
        w.cells = cells;
        self.origin = next;
        self.active = new;
        w.rebuild_shifted(cell(delta));
        true
    }
    pub fn active_chunks(&self) -> usize {
        self.active.len()
    }
    pub(crate) fn center(&mut self) {
        // Stream around the actual view, including camera lag and the look-up offset.
        let d = self.camera - self.origin - xy(SIZE) * 0.5;
        let mut anchor = key(self.origin);
        if d.x.abs() > CW as f32 * 0.5 + 10. {
            anchor.0 += (d.x / CW as f32).round() as i32
        }
        if d.y.abs() > CH as f32 * 0.5 + 10. {
            anchor.1 += (d.y / CH as f32).round() as i32
        }
        let start = self
            .world
            .timings
            .as_ref()
            .map(|_| std::time::Instant::now());
        self.blocked = !self.shift(anchor);
        self.stream_ms = start.map_or(0., |t| t.elapsed().as_secs_f64() * 1000.);
    }
    pub fn solid(&self, p: V) -> bool {
        let p = p - self.origin;
        let (i, j) = (p.x.floor() as i32, p.y.ceil() as i32);
        (i - 2..=i + 2).any(|x| (j - 10..j).any(|y| self.world.at((x, y)) != AIR))
    }
    fn movement(&mut self, input: Input) {
        self.thrust = self.hover || input.lift || input.fly.is_some();
        if self.powers.boost_ticks > 0 {
            // Preserve the launch through hover braking. Use the ordinary collision sweep.
            self.powers.boost_ticks -= 1;
            self.vel.y = (self.vel.y + 2.9).min(120.);
        } else if let Some(goal) = input.fly {
            let d = goal - self.pos + v(0., 5.);
            self.vel = self.vel.lerp((d * 5.).clamp_length_max(60.), 0.24)
        } else {
            self.vel.x += (input.axis * if self.thrust { 56. } else { 43. } - self.vel.x) * 0.35;
            if self.hover || input.lift {
                self.vel.y +=
                    (55. * (input.down as i32 - input.lift as i32) as f32 - self.vel.y) * 0.26
            } else {
                self.vel.y = (self.vel.y + if input.down { 5. } else { 2.9 }).min(85.)
            }
        }
        for _ in 0..2 {
            let p = self.pos + v(self.vel.x / 120., 0.);
            if !self.solid(p) {
                self.pos = p
            } else if self.grounded && !self.solid(p - v(0., 2.)) {
                self.pos = p - v(0., 2.)
            } else {
                self.vel.x = 0.
            }
            let p = self.pos + v(0., self.vel.y / 120.);
            let mut standing = false;
            if self.vel.y >= 0. {
                if let Some(y) = self
                    .world
                    .rigid
                    .platform(self.pos - self.origin, p.y - self.pos.y)
                {
                    let landing = v(p.x, y + self.origin.y);
                    if !self.solid(landing) {
                        self.pos = landing;
                        standing = true;
                    }
                }
            }
            if standing || self.solid(p) {
                if self.vel.y > 0. && !standing {
                    self.pos.y = self.pos.y.ceil()
                }
                self.vel.y = 0.
            } else {
                self.pos = p
            }
            self.grounded = standing || self.solid(self.pos + v(0., 0.15))
        }
        if self.grounded {
            self.walk += self.vel.x.abs() / 60.
        }
        // Even when a load fails, keep the widest zoom inside the loaded terrain.
        let half = xy(VIEW) * 0.5;
        self.camera = self
            .camera
            .lerp(self.pos - v(0., 13.), 0.15)
            .clamp(self.origin + half, self.origin + xy(SIZE) - half)
    }
    pub fn kick(&mut self, target: V) -> bool {
        let p = self.pos - v(0., 4.) - self.origin;
        let aim = (target - self.origin - p).normalize_or_zero();
        if aim == V::ZERO {
            return false;
        }
        // Sweep the boot along a narrow fan. Stop each ray at solid terrain.
        let mut hit = None;
        for angle in [0., -0.12, 0.12, -0.25, 0.25, -0.4, 0.4] {
            let dir = V::from_angle(angle).rotate(aim);
            for i in 1..=28 {
                let contact = p + dir * (i as f32 * 0.5);
                if self.world.at(cell(contact)) != AIR {
                    break;
                }
                if let Some((&h, _)) = self
                    .world
                    .rigid
                    .parts
                    .iter()
                    .find(|(h, b)| self.world.rigid.contains(**h, b, contact))
                {
                    hit = Some((h, contact));
                    break;
                }
                if self
                    .wildlife
                    .kick(contact, (aim - V::Y * 0.48).normalize_or_zero())
                {
                    self.boot = Some((aim, self.world.tick, true));
                    return true;
                }
            }
            if hit.is_some() {
                break;
            }
        }
        self.boot = Some((aim, self.world.tick, hit.is_some()));
        if let Some((h, contact)) = hit {
            let dir = (aim - V::Y * 0.48).normalize_or_zero();
            self.world.rigid.kick(h, dir, contact);
            true
        } else {
            false
        }
    }
    pub fn shoot(&mut self, target: V) {
        self.strike(target, 10.);
        self.cooldown = 13;
    }
    pub(crate) fn strike(&mut self, target: V, radius: f32) {
        let p = self.pos - v(0., 5.) - self.origin;
        let d = target - self.origin - p;
        let n = (d.length() * 2.).ceil().max(1.) as usize;
        let mut hit = p;
        for i in 1..=n {
            hit = p + d * (i as f32 / n as f32);
            if self.world.at(cell(hit)) != AIR
                || self.world.rigid.occupied(hit)
                || self.wildlife.mobs.iter().any(|m| m.contains(hit))
            {
                break;
            }
        }
        self.world.cut(hit, radius, Tool::Blast);
        self.tracer = Some((p + self.origin, hit + self.origin, self.world.tick));
    }
    pub fn advance(&mut self, input: Input) {
        if self.health > 0 {
            self.center()
        }
        self.advance_local(input, &entities::catalog().rules)
    }
    pub(crate) fn advance_local(&mut self, input: Input, rules: &powers::Rules) {
        if self.health == 0 {
            return;
        }
        self.grace = self.grace.saturating_sub(1);
        self.hurt_flash = self.hurt_flash.saturating_sub(1);
        self.movement(input);
        self.cooldown = self.cooldown.saturating_sub(1);
        if self
            .boot
            .is_some_and(|(_, tick, _)| self.world.tick - tick >= 18)
        {
            self.boot = None
        }
        let equipped = self.powers.equipped().is_some();
        self.cast_with(
            if input.kick.is_none() {
                input.aim
            } else {
                None
            },
            rules,
        );
        if let Some(t) = input.kick {
            if self.boot.is_none() {
                self.kick(t);
            }
        } else if let Some(t) = input.aim {
            if self.cooldown == 0 && !equipped {
                self.shoot(t)
            }
        }
        let player = self.pos - self.origin - v(0., 5.);
        self.move_bolts();
        self.wildlife.colliders(&mut self.world);
        gameplay::advance(&mut self.world, Some((player, self.vel)));
        let (kills, hp) = (self.wildlife.kills, self.health);
        if let Some((damage, push)) = self.wildlife.tick(&mut self.world, player) {
            if self.grace == 0 {
                self.health = (self.health - damage).max(0);
                self.grace = 36;
                self.hurt_flash = 12;
                self.vel += push;
            }
        }
        self.world_events(kills, hp, rules);
    }
}
fn place(cells: &mut [u8], page: &Page, offset: V) {
    let (x, y) = cell(offset);
    for j in 0..CH {
        let d = ((j + y) * SIZE.0 + x) as usize;
        cells[d..d + CW as usize]
            .copy_from_slice(&page.cells[(j * CW) as usize..((j + 1) * CW) as usize])
    }
}
