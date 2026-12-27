use crate::{
    fluid::{Particle, KINDS, LIMIT},
    solids::{Piece, Pose},
    terrain::*,
    world::{Tool, World},
    *,
};
use rayon::prelude::*;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::PathBuf,
};
pub const SIZE: Cell = (CW * 6, CH * 7);
pub const HOME: Cell = (-1, -2);
pub const START: V = V::new(144., 96.);
pub const VIEW: Cell = (192, 108);
fn keys((x, y): Cell) -> impl Iterator<Item = Cell> {
    (x..x + 6).flat_map(move |i| (y..y + 7).map(move |j| (i, j)))
}
fn origin((x, y): Cell) -> V {
    xy((x * CW, y * CH))
}
fn key(p: V) -> Cell {
    cell(p / xy((CW, CH)))
}
fn file(dir: &tempfile::TempDir, (x, y): Cell) -> PathBuf {
    dir.path().join(format!("{x}_{y}.lz4"))
}
impl Page {
    fn store(&self, path: PathBuf) -> io::Result<()> {
        let mut bytes = self.cells.clone();
        for q in &self.p {
            bytes.extend([q.kind as u8, q.tag]);
            for x in [q.p.x, q.p.y, q.vel.x, q.vel.y, q.life, q.exposure] {
                bytes.extend(x.to_le_bytes())
            }
        }
        fs::write(path, lz4_flex::compress_prepend_size(&bytes))
    }
    fn load(path: PathBuf) -> io::Result<Self> {
        let raw =
            lz4_flex::decompress_size_prepended(&fs::read(path)?).map_err(io::Error::other)?;
        if raw.len() < AREA || !(raw.len() - AREA).is_multiple_of(26) {
            return Err(io::Error::other("invalid page"));
        }
        let mut p = vec![];
        for b in raw[AREA..].as_chunks::<26>().0 {
            let f = |k: usize| f32::from_le_bytes(b[k..k + 4].try_into().unwrap());
            p.push(Particle {
                kind: KINDS[b[0] as usize],
                tag: b[1],
                p: v(f(2), f(6)),
                vel: v(f(10), f(14)),
                life: f(18),
                exposure: f(22),
            })
        }
        Ok(Self {
            cells: raw[..AREA].to_vec(),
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
    pub world: World,
    pub seed: u32,
    pub pos: V,
    pub vel: V,
    pub camera: V,
    pub origin: V,
    pub grounded: bool,
    pub hover: bool,
    pub thrust: bool,
    pub walk: f32,
    pub blocked: bool,
    cooldown: u32,
    pub boot: Option<(V, usize, bool)>,
    active: HashSet<Cell>,
    saved: tempfile::TempDir,
    frozen: HashMap<Cell, Vec<(Piece, Pose)>>,
}
impl Mine {
    pub fn new(seed: u32) -> Self {
        let mut mine = Self {
            world: World::new(SIZE, true, seed as u64),
            seed,
            pos: START,
            vel: V::ZERO,
            camera: START - v(0., 16.),
            origin: V::ZERO,
            grounded: false,
            hover: false,
            thrust: false,
            walk: 0.,
            blocked: false,
            cooldown: 0,
            boot: None,
            active: HashSet::new(),
            saved: tempfile::tempdir().expect("create temporary mine"),
            frozen: HashMap::new(),
        };
        assert!(mine.shift(HOME));
        mine
    }
    pub fn home(&mut self) {
        if self.shift(HOME) {
            self.pos = START;
            self.camera = self.pos - v(0., 13.);
            self.vel = V::ZERO
        }
    }
    pub fn viewport(&self) -> V {
        self.camera.round() - xy(VIEW) * 0.5
    }
    pub fn shift(&mut self, anchor: Cell) -> bool {
        let next = origin(anchor);
        if !self.active.is_empty() && self.origin == next {
            return true;
        }
        let new: HashSet<_> = keys(anchor).collect();
        let seed = self.seed;
        let dir = &self.saved;
        let incoming: Vec<_> = keys(anchor).filter(|k| !self.active.contains(k)).collect();
        let incoming: io::Result<Vec<_>> = incoming
            .into_par_iter()
            .map(|k| {
                let path = file(dir, k);
                let page = if path.exists() {
                    Page::load(path)?
                } else {
                    generate(seed, k)
                };
                Ok((k, page))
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
            let mut page = Page {
                cells: vec![0; AREA],
                p: vec![],
            };
            for j in 0..CH as usize {
                let i = (sy as usize + j) * width + sx as usize;
                page.cells[j * CW as usize..(j + 1) * CW as usize]
                    .copy_from_slice(&w.cells[i..i + CW as usize]);
            }
            if new.contains(&k) {
                place(&mut cells, &page, origin(k) - next)
            } else {
                outgoing.insert(k, page);
            }
        }
        let mut particles = Vec::with_capacity(w.p.len());
        let mut fresh = vec![];
        for mut q in w.p.iter().copied() {
            let local_key = key(q.p);
            let old = key(self.origin);
            let k = (local_key.0 + old.0, local_key.1 + old.1);
            if let Some(page) = outgoing.get_mut(&k) {
                q.p -= origin(local_key);
                page.p.push(q)
            } else {
                q.p += self.origin - next;
                particles.push(q)
            }
        }
        for (k, page) in incoming {
            let d = origin(k) - next;
            place(&mut cells, &page, d);
            particles.extend(page.p.iter().copied().map(|mut q| {
                q.p += d;
                q
            }));
            if !file(dir, k).exists() {
                fresh.push((k, page))
            }
        }
        if particles.len() > LIMIT {
            return false;
        }
        for (k, page) in outgoing {
            if let Err(err) = page.store(file(dir, k)) {
                eprintln!("Writing mine: {err}");
                return false;
            }
        }
        for q in &mut particles {
            q.p = q.p.clamp(V::ZERO, xy(SIZE) - V::splat(0.0001))
        }
        let delta = self.origin - next;
        for h in w.rigid.parts.keys().copied().collect::<Vec<_>>() {
            let mut s = w.rigid.pose(h);
            if point_in(s.pos + delta, xy(SIZE)) {
                w.rigid.translate(h, s.pos + delta)
            } else {
                s.pos += self.origin;
                self.frozen.entry(key(s.pos)).or_default().push({
                    let mut part = w.rigid.remove(h);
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
                    w.rigid.insert(b, s);
                }
            }
        }
        for b in &mut w.blasts {
            b.0 += delta
        }
        w.heat = std::mem::take(&mut w.heat)
            .into_iter()
            .filter_map(|(c, t)| {
                let p = xy(c) * 4. + delta;
                point_in(p, xy(SIZE)).then_some((cell(p / 4.), t))
            })
            .collect();
        for (k, page) in fresh {
            props::populate(seed, k, &page, origin(k) - next, w);
        }
        w.p = particles;
        w.cells = cells;
        self.origin = next;
        self.active = new;
        w.rebuild();
        true
    }
    fn center(&mut self) {
        let d = self.pos - self.origin - xy(SIZE) * 0.5;
        let mut anchor = key(self.origin);
        if d.x.abs() > 50. {
            anchor.0 += (d.x / CW as f32).round() as i32
        }
        if d.y.abs() > 40. {
            anchor.1 += (d.y / CH as f32).round() as i32
        }
        self.blocked = !self.shift(anchor)
    }
    pub fn solid(&self, p: V) -> bool {
        let p = p - self.origin;
        let (i, j) = (p.x.floor() as i32, p.y.ceil() as i32);
        (i - 2..=i + 2).any(|x| (j - 10..j).any(|y| self.world.at((x, y)) != AIR))
    }
    fn movement(&mut self, input: Input) {
        self.center();
        self.thrust = self.hover || input.lift || input.fly.is_some();
        if let Some(goal) = input.fly {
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
                if let Some((&h, _)) = self.world.rigid.parts.iter().find(|(h, b)| {
                    b.cells
                        .contains(&cell(self.world.rigid.pose(**h).local(contact) + b.origin))
                }) {
                    hit = Some((h, contact));
                    break;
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
        let p = self.pos - v(0., 5.) - self.origin;
        let d = target - self.origin - p;
        let n = (d.length() * 2.).ceil().max(1.) as usize;
        let mut hit = p;
        for i in 1..=n {
            hit = p + d * (i as f32 / n as f32);
            if self.world.at(cell(hit)) != AIR || self.world.rigid.occupied(hit) {
                break;
            }
        }
        self.world.cut(hit, 10., Tool::Blast);
        self.cooldown = 13
    }
    pub fn advance(&mut self, input: Input) {
        self.movement(input);
        self.cooldown = self.cooldown.saturating_sub(1);
        if self
            .boot
            .is_some_and(|(_, tick, _)| self.world.tick - tick >= 18)
        {
            self.boot = None
        }
        if let Some(t) = input.kick {
            if self.boot.is_none() {
                self.kick(t);
            }
        } else if let Some(t) = input.aim {
            if self.cooldown == 0 {
                self.shoot(t)
            }
        }
        self.world
            .advance(Some((self.pos - self.origin - v(0., 5.), self.vel)))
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
