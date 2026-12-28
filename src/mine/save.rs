//! Expedition checkpoints. The live stream cache stays private to each Mine.
//! An archive contains a manifest, the active window in solver order, then one
//! compressed page per dormant chunk. No paths or process-local handles on disk.
use super::*;
use crate::props::Prop;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{BufReader, BufWriter, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const MAGIC: &[u8; 6] = b"STRATA";
const VERSION: u16 = 1;
const MAX_MANIFEST: usize = 64 * 1024 * 1024;

pub(super) fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

// JSON object keys can't be (x, y) pairs. Keep coordinates numeric and reject duplicates.
pub(crate) mod cell_map {
    use super::*;
    pub fn serialize<S: serde::Serializer, T: Serialize>(
        map: &HashMap<Cell, T>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
        d: D,
    ) -> Result<HashMap<Cell, T>, D::Error> {
        let mut map = HashMap::new();
        for (k, value) in Vec::<(Cell, T)>::deserialize(d)? {
            if map.insert(k, value).is_some() {
                return Err(serde::de::Error::custom("duplicate cell"));
            }
        }
        Ok(map)
    }
}

#[derive(Serialize, Deserialize)]
struct Body {
    // Active poses and chains are window-relative. Frozen ones are world-relative.
    frozen: bool,
    pose: Pose,
    cells: Vec<Cell>,
    stone: bool,
    prop: Option<Prop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    script: Option<engine::script::Instance>,
    pivot: Option<Cell>,
    target: Option<usize>,
}

#[derive(Serialize, Deserialize)]
struct State {
    seed: u32,
    #[serde(default)]
    world_key: u32,
    #[serde(default)]
    material_keys: Vec<String>,
    anchor: Cell,
    pages: Vec<Cell>,
    tick: usize,
    rng: u64,
    params: [f32; 6],
    #[serde(with = "cell_map")]
    heat: HashMap<Cell, f32>,
    #[serde(default, with = "cell_map", skip_serializing_if = "HashMap::is_empty")]
    frozen_heat: HashMap<Cell, Vec<(Cell, f32)>>,
    blasts: Vec<(V, f32, usize)>,
    shockwaves: Vec<(V, f32)>,
    bodies: Vec<Body>,
    wildlife: monsters::Wildlife,
    #[serde(default)]
    powers: powers::Powers,
    health: i32,
    grace: u16,
    hurt_flash: u8,
    pos: V,
    vel: V,
    camera: V,
    zoom: Zoom,
    grounded: bool,
    hover: bool,
    thrust: bool,
    walk: f32,
    cooldown: u32,
    boot: Option<(V, usize, bool)>,
}

impl State {
    fn capture(g: &Mine, pages: Vec<Cell>) -> Self {
        let w = &g.world;
        let parts: Vec<_> = w
            .rigid
            .parts
            .iter()
            .map(|(&h, b)| (b, w.rigid.pose(h), false))
            .chain(g.frozen.values().flatten().map(|(b, s)| (b, *s, true)))
            .collect();
        let ids: HashMap<_, _> = parts
            .iter()
            .enumerate()
            .map(|(i, (b, ..))| (b.id(), i))
            .collect();
        let bodies = parts
            .into_iter()
            .map(|(b, pose, frozen)| Body {
                frozen,
                pose,
                cells: b.cells.iter().copied().collect(),
                stone: b.stone,
                prop: b.prop,
                script: b.script.clone(),
                pivot: b.pivot,
                target: b.target.and_then(|id| ids.get(&id).copied()),
            })
            .collect();
        Self {
            seed: g.seed,
            world_key: g.map.key,
            material_keys: engine::materials::registry()
                .extras()
                .iter()
                .map(|m| {
                    let key: &'static str = m.kind.into();
                    key.to_owned()
                })
                .collect(),
            anchor: key(g.origin),
            pages,
            tick: w.tick,
            rng: w.rng.get_seed(),
            params: w.params,
            heat: w.heat.clone(),
            frozen_heat: g.frozen_heat.clone(),
            blasts: w.blasts.clone(),
            shockwaves: w.shockwaves.clone(),
            bodies,
            wildlife: g.wildlife.clone(),
            powers: g.powers.clone(),
            health: g.health,
            grace: g.grace,
            hurt_flash: g.hurt_flash,
            pos: g.pos,
            vel: g.vel,
            camera: g.camera,
            zoom: g.zoom,
            grounded: g.grounded,
            hover: g.hover,
            thrust: g.thrust,
            walk: g.walk,
            cooldown: g.cooldown,
            boot: g.boot,
        }
    }

    fn validate(&self, seed: u32) -> io::Result<()> {
        let valid_key = |(x, y): Cell| x.unsigned_abs() < 200_000 && y.unsigned_abs() < 200_000;
        if self.seed != seed || !valid_key(self.anchor) || self.pages.iter().any(|&k| !valid_key(k))
        {
            return Err(invalid("wrong seed or invalid chunk coordinates"));
        }
        let base = origin(self.anchor);
        let near = |p: V| p.is_finite() && p.abs().max_element() < 20_000_000.;
        let speed = |p: V| p.length() < 10000.;
        let blast = |p: V, r: f32| near(p) && (0.0..=1000.).contains(&r);
        if !(0..=100).contains(&self.health)
            || !point_in(self.pos - base, xy(SIZE))
            || !point_in(self.camera - base, xy(SIZE))
            || !speed(self.vel)
            || !self.walk.is_finite()
            || self.tick > usize::MAX / 1024
            || self
                .boot
                .is_some_and(|(d, t, _)| !speed(d) || t > self.tick)
            || !self.wildlife.valid()
            || !self.powers.valid()
            || self
                .params
                .iter()
                .any(|p| !p.is_finite() || p.abs() > 10000.)
            || self
                .heat
                .iter()
                .any(|(&c, t)| !point_in(xy(c) * 4., xy(SIZE)) || !(0.0..=1.5).contains(t))
            || self
                .blasts
                .iter()
                .any(|&(p, r, t)| !blast(p, r) || t > self.tick)
            || self.shockwaves.iter().any(|&(p, r)| !blast(p, r))
        {
            return Err(invalid("invalid expedition state"));
        }
        if !self.frozen_heat.is_empty() {
            let pages: HashSet<_> = self.pages.iter().copied().collect();
            for (k, samples) in &self.frozen_heat {
                let mut seen = HashSet::new();
                if !pages.contains(k)
                    || samples.is_empty()
                    || samples.iter().any(|&(c, t)| {
                        !(0..CW / 4).contains(&c.0)
                            || !(0..CH / 4).contains(&c.1)
                            || !(0.0..=1.5).contains(&t)
                            || !seen.insert(c)
                    })
                {
                    return Err(invalid("invalid dormant heat samples"));
                }
            }
        }
        let mut budget = 16_000_000usize;
        for (i, b) in self.bodies.iter().enumerate() {
            let s = b.pose;
            if !near(s.pos)
                || !speed(s.vel)
                || !s.angle.is_finite()
                || s.spin.abs() > 10000.
                || !s.spin.is_finite()
                || b.cells.is_empty()
                || b.pivot.is_some_and(|c| !b.cells.contains(&c))
                || b.target.is_some_and(|j| j == i || j >= self.bodies.len())
                || b.prop.is_some_and(|p| !p.valid())
                || b.script.as_ref().is_some_and(|s| !s.valid())
                || b.prop.and_then(Prop::chain).is_some_and(|c| {
                    !near(c.anchor)
                        || !(1..=3).contains(&c.links)
                        || !(0.1..=2000.).contains(&c.length)
                        || b.pivot.is_some()
                })
            {
                return Err(invalid("invalid body or joint"));
            }
            let mut min = V::splat(f32::MAX);
            let mut max = V::splat(f32::MIN);
            for &c in &b.cells {
                let p = xy(c);
                if p.abs().max_element() > 2048. {
                    return Err(invalid("invalid body cell"));
                }
                min = min.min(p);
                max = max.max(p);
            }
            let size = max - min + V::ONE;
            budget = budget
                .checked_sub((size.x * size.y) as usize)
                .ok_or_else(|| invalid("body geometry too large"))?;
        }
        Ok(())
    }

    fn restore(self, active: Page) -> io::Result<Mine> {
        let mut g = Mine::empty(self.seed)?;
        g.origin = origin(self.anchor);
        g.active = keys(self.anchor).collect();
        g.health = self.health;
        g.grace = self.grace;
        g.hurt_flash = self.hurt_flash;
        g.pos = self.pos;
        g.vel = self.vel;
        g.camera = self.camera;
        g.zoom = self.zoom;
        g.grounded = self.grounded;
        g.hover = self.hover;
        g.thrust = self.thrust;
        g.walk = self.walk;
        g.cooldown = self.cooldown;
        g.boot = self.boot;
        g.wildlife = self.wildlife;
        g.powers = self.powers;
        g.frozen_heat = self.frozen_heat;
        let w = &mut g.world;
        w.cells = active.cells;
        w.p = active.p;
        w.tick = self.tick;
        w.params = self.params;
        w.rng = fastrand::Rng::with_seed(self.rng);
        w.heat = self.heat;
        w.blasts = self.blasts;
        w.shockwaves = self.shockwaves;
        w.rebuild();
        let mut parts = Vec::new();
        for b in self.bodies {
            let n = b.cells.len();
            let cells: solids::Cells = b.cells.into_iter().collect();
            if cells.len() != n {
                return Err(invalid("duplicate body cell"));
            }
            let mut piece = Piece::new(cells, b.stone);
            piece.prop = b.prop;
            piece.script = b.script;
            piece.pivot = b.pivot;
            parts.push((piece, b.pose, b.frozen, b.target));
        }
        // Allocate all identities before reconnecting, including links across the active boundary.
        let ids: Vec<_> = parts.iter().map(|(p, ..)| p.id()).collect();
        for (mut piece, pose, frozen, target) in parts {
            piece.target = target.map(|i| ids[i]);
            if frozen {
                g.frozen
                    .entry(key(pose.pos))
                    .or_default()
                    .push((piece, pose));
            } else {
                w.rigid.resume(piece, pose);
            }
        }
        Ok(g)
    }
}

pub(super) fn unpack(bytes: &[u8], limit: usize) -> io::Result<Vec<u8>> {
    let (n, data) =
        lz4_flex::block::uncompressed_size(bytes).map_err(|_| invalid("missing block size"))?;
    if n > limit {
        return Err(invalid("oversized compressed block"));
    }
    let decoded = lz4_flex::decompress(data, n).map_err(|_| invalid("damaged block"))?;
    if decoded.len() != n {
        return Err(invalid("wrong block size"));
    }
    Ok(decoded)
}

fn write_block(out: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(&crc32fast::hash(bytes).to_le_bytes())?;
    out.write_all(bytes)
}
fn read_block(input: &mut impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut word = [0; 4];
    input.read_exact(&mut word)?;
    let n = u32::from_le_bytes(word) as usize;
    if n > lz4_flex::block::get_maximum_output_size(limit) + 4 {
        return Err(invalid("oversized archive block"));
    }
    input.read_exact(&mut word)?;
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    if crc32fast::hash(&bytes) != u32::from_le_bytes(word) {
        return Err(invalid("checkpoint checksum mismatch"));
    }
    Ok(bytes)
}

/// An owned view of one completed tick. The writer never borrows the live solvers.
pub(crate) struct Snapshot {
    state: State,
    active: Page,
    cache: cache::Cache,
}

impl Snapshot {
    pub fn capture(g: &Mine) -> Self {
        Self {
            state: State::capture(g, Vec::new()),
            active: Page {
                cells: g.world.cells.clone(),
                p: g.world.p.clone(),
            },
            cache: g.cache.clone(),
        }
    }
}

#[cfg(test)]
fn write_archive(g: &Mine, out: impl Write) -> io::Result<()> {
    write_snapshot(Snapshot::capture(g), out)
}

fn write_snapshot(snapshot: Snapshot, mut out: impl Write) -> io::Result<()> {
    let Snapshot {
        mut state,
        active,
        cache,
    } = snapshot;
    state.pages.extend(cache.keys());
    state.pages.sort_unstable();
    state.validate(state.seed)?;
    let json = serde_json::to_vec(&state)?;
    if json.len() > MAX_MANIFEST {
        return Err(invalid("expedition manifest too large"));
    }
    out.write_all(MAGIC)?;
    out.write_all(&VERSION.to_le_bytes())?;
    write_block(&mut out, &lz4_flex::compress_prepend_size(&json))?;
    write_block(&mut out, &Page::encode(&active.cells, &active.p))?;
    for k in state.pages {
        let bytes = cache
            .read(k)?
            .ok_or_else(|| invalid("missing dormant chunk"))?;
        write_block(&mut out, &bytes)?;
    }
    out.flush()
}

fn read_archive(mut input: impl Read, seed: u32) -> io::Result<Mine> {
    let mut header = [0; 8];
    input.read_exact(&mut header)?;
    if &header[..6] != MAGIC {
        return Err(invalid("unknown file type"));
    }
    if header[6..] != VERSION.to_le_bytes() {
        return Err(io::Error::new(
            ErrorKind::Unsupported,
            "unsupported save version",
        ));
    }
    let bytes = read_block(&mut input, MAX_MANIFEST)?;
    let mut state: State = serde_json::from_slice(&unpack(&bytes, MAX_MANIFEST)?).map_err(|e| {
        if e.to_string().contains("Missing material or phase mismatch") {
            io::Error::new(
                ErrorKind::Unsupported,
                "Restore the original material pack for this expedition.",
            )
        } else {
            invalid(&e.to_string())
        }
    })?;
    if state.world_key != worldgen::active().key {
        return Err(io::Error::new(
            ErrorKind::Unsupported,
            "Restore the world.json layout used by this checkpoint.",
        ));
    }
    if let Some(script) = state
        .bodies
        .iter()
        .filter_map(|b| b.script.as_ref())
        .find(|s| !crate::entities::catalog().scripts().contains(&s.name))
    {
        return Err(io::Error::new(
            ErrorKind::Unsupported,
            format!(
                "Restore the {} function in behaviors.rhai for this expedition.",
                script.name
            ),
        ));
    }
    if let Some(name) = state
        .powers
        .missing()
        .or_else(|| state.wildlife.missing_brain())
    {
        return Err(io::Error::new(
            ErrorKind::Unsupported,
            format!("Restore {name} in the Expedition pack to open this save."),
        ));
    }
    if !state.wildlife.known_creatures() {
        return Err(io::Error::new(
            ErrorKind::Unsupported,
            "Restore the original creature IDs and skins for this expedition.",
        ));
    }
    state.validate(seed)?;
    // Only reject a missing material if this save actually contains it.
    // Reordering definitions must never silently reinterpret dormant particles.
    let extras: Vec<_> = std::mem::take(&mut state.material_keys)
        .into_iter()
        .map(|key| {
            fluid::Kind::try_from(key)
                .ok()
                .filter(|k| (*k as usize) >= KINDS.len())
        })
        .collect();
    let remap = extras
        .iter()
        .enumerate()
        .any(|(i, k)| k.map(|k| k as usize) != Some(KINDS.len() + i));
    let pages = std::mem::take(&mut state.pages);
    let window = read_block(&mut input, (SIZE.0 * SIZE.1) as usize + LIMIT * 26)?;
    let mut g = state.restore(Page::decode_with(&window, SIZE, Some(&extras))?)?;
    let mut seen = g.active.clone();
    for k in pages {
        if !seen.insert(k) {
            return Err(invalid("duplicate chunk"));
        }
        let bytes = read_block(&mut input, AREA + LIMIT * 26)?;
        let page = Page::decode_with(&bytes, (CW, CH), Some(&extras))?;
        g.cache.insert(
            k,
            if remap {
                Page::encode(&page.cells, &page.p)
            } else {
                bytes
            },
        );
        g.cache.trim(usize::MAX)?;
    }
    if input.read(&mut [0])? != 0 {
        return Err(invalid("unexpected data after last chunk"));
    }
    Ok(g)
}

/// One writer per seed. The backup is replaced only when the primary has loaded successfully.
pub(crate) struct Slot {
    _lock: File,
    main: PathBuf,
    backup: PathBuf,
    seed: u32,
    keep_main: bool,
}

impl Slot {
    pub fn open(root: &Path, seed: u32) -> io::Result<(Self, Option<Mine>)> {
        let key = worldgen::active().key;
        let root = if key == 0 {
            root.to_owned()
        } else {
            root.join(format!("world-{key:08x}"))
        };
        fs::create_dir_all(&root)?;
        let path = |ext: &str| root.join(format!("{seed}.{ext}"));
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path("lock"))?;
        lock.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => {
                io::Error::other("Another window is already using this seed.")
            }
            fs::TryLockError::Error(e) => e,
        })?;
        let mut slot = Self {
            _lock: lock,
            main: path("strata"),
            backup: path("bak"),
            seed,
            keep_main: false,
        };
        let load = |p: &Path| read_archive(BufReader::new(File::open(p)?), seed);
        match load(&slot.main) {
            Ok(g) => {
                slot.keep_main = true;
                Ok((slot, Some(g)))
            }
            Err(e) if e.kind() == ErrorKind::NotFound && !slot.backup.try_exists()? => {
                Ok((slot, None))
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::InvalidData | ErrorKind::UnexpectedEof | ErrorKind::NotFound
                ) =>
            {
                let g = load(&slot.backup)
                    .map_err(|b| io::Error::other(format!("{e}, backup unavailable ({b})")))?;
                eprintln!("Recovered seed {seed} from backup after {e}");
                Ok((slot, Some(g)))
            }
            Err(e) => Err(e),
        }
    }

    pub fn recovered(&self) -> bool {
        !self.keep_main
    }

    pub fn save(&mut self, g: &Mine) -> io::Result<()> {
        self.commit(Snapshot::capture(g))
    }

    pub fn commit(&mut self, snapshot: Snapshot) -> io::Result<()> {
        if snapshot.state.seed != self.seed {
            return Err(invalid("wrong save slot"));
        }
        let dir = self.main.parent().unwrap();
        let mut next = NamedTempFile::new_in(dir)?;
        write_snapshot(snapshot, BufWriter::new(&mut next))?;
        next.as_file().sync_all()?;
        // Prove the entire candidate can be restored before rotating either file.
        drop(read_archive(BufReader::new(next.reopen()?), self.seed)?);
        if self.keep_main {
            let mut prior = NamedTempFile::new_in(dir)?;
            io::copy(&mut File::open(&self.main)?, &mut prior)?;
            prior.as_file().sync_all()?;
            prior.persist(&self.backup)?;
        }
        next.persist(&self.main)?;
        self.keep_main = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fluid::Kind,
        monsters::{Monster, Species},
        regions::Region,
    };

    #[test]
    fn dormant_variant_requires_its_original_definition() {
        let mut g = Mine::new(37);
        let mut m = Monster::spawn(
            crate::entities::catalog().get("Seeder").unwrap(),
            g.pos - g.origin,
        );
        m.hp = 17;
        g.wildlife.mobs.push(m);
        let pos = g.pos - g.origin + v(20., -10.);
        let capsule = crate::engine::props::Capsule {
            material: Kind::Frost,
            count: 152,
            kick: 88,
            impact: 6,
            blast: 7,
            armed: false,
        };
        let h = Prop::Capsule(capsule).spawn(&mut g.world, pos);
        g.world.rigid.kick(h, V::X, pos);
        g.travel(Region::Caldera);
        let mut bytes = vec![];
        write_archive(&g, &mut bytes).unwrap();
        let mut restored = read_archive(&bytes[..], 37).unwrap();
        restored.home();
        assert!(restored.world.rigid.parts.values().any(|b|matches!(b.prop, Some(Prop::Capsule(c)) if c.armed && c.material == Kind::Frost && c.count==152)));
        let m = restored
            .wildlife
            .mobs
            .iter_mut()
            .find(|m| m.profile().id == "Seeder" && m.hp == 17)
            .unwrap();
        let mut data = serde_json::to_value(&*m).unwrap();
        data["template"] = serde_json::json!("Missing");
        *m = serde_json::from_value(data).unwrap();
        restored.travel(Region::Caldera);
        bytes.clear();
        write_archive(&restored, &mut bytes).unwrap();
        assert!(matches!(read_archive(&bytes[..],37),Err(e) if e.kind()==ErrorKind::Unsupported));
    }
    #[test]
    fn running_world_survives_close_and_reopen() {
        let root = tempfile::tempdir().unwrap();
        let (mut slot, empty) = Slot::open(root.path(), 37).unwrap();
        assert!(empty.is_none());
        assert!(Slot::open(root.path(), 37).is_err());
        let mut g = Mine::new(37);
        g.hover = true;
        g.zoom = Zoom::Close;
        for _ in 0..20 {
            g.advance(Input {
                axis: 1.,
                ..Default::default()
            });
        }
        g.health = 47;
        g.grace = 19;
        g.hurt_flash = 7;
        g.cooldown = 8;
        g.boot = Some((V::X, g.world.tick - 2, true));
        g.wildlife.kills = 5;
        g.world.heat.insert((8, 4), 1.1);
        g.world.blasts.push((v(20., 30.), 3., g.world.tick));
        let mut mob = Monster::new(Species::Eye, v(142., 131.));
        mob.hp = 6;
        mob.windup = 8;
        g.wildlife.mobs.push(mob);
        let mobs = serde_json::to_value(&g.wildlife).unwrap();
        let particles = Page::encode(&g.world.cells, &g.world.p);
        let (pos, vel, camera, rng) = (g.pos, g.vel, g.camera, g.world.rng.get_seed());
        slot.save(&g).unwrap();
        drop((slot, g));
        let (slot, loaded) = Slot::open(root.path(), 37).unwrap();
        assert!(!slot.recovered());
        let mut g = loaded.unwrap();
        assert_eq!(
            (g.health, g.grace, g.hurt_flash, g.cooldown),
            (47, 19, 7, 8)
        );
        assert_eq!(g.boot, Some((V::X, 18, true)));
        assert_eq!(
            (g.pos, g.vel, g.camera, g.hover, g.zoom),
            (pos, vel, camera, true, Zoom::Close)
        );
        assert_eq!(g.world.rng.get_seed(), rng);
        assert_eq!(g.world.heat[&(8, 4)], 1.1);
        assert_eq!(g.world.blasts.last().unwrap().2, 20);
        assert_eq!(serde_json::to_value(&g.wildlife).unwrap(), mobs);
        assert_eq!(Page::encode(&g.world.cells, &g.world.p), particles);
        g.advance(Input::default());
        assert_eq!((g.world.tick, g.cooldown, g.grace), (21, 7, 18));
    }

    #[test]
    fn kicked_fuse_freezes_during_travel_and_resumes_after_restart() {
        let mut g = Mine::new(37);
        let at = v(131., 91.);
        let h = *g
            .world
            .rigid
            .parts
            .keys()
            .find(|&&h| g.world.rigid.pose(h).pos.distance(at - g.origin) < 1.)
            .unwrap();
        g.world.rigid.parts.get_mut(&h).unwrap().script =
            Some(engine::script::Instance::new("kick_fuse").unwrap());
        assert!(g.kick(at));
        for _ in 0..11 {
            g.advance(Input::default());
        }
        g.travel(Region::Caldera);
        for _ in 0..10 {
            g.advance(Input::default());
        }
        let mut bytes = Vec::new();
        write_archive(&g, &mut bytes).unwrap();
        let mut restored = read_archive(&bytes[..], 37).unwrap();
        restored.home();
        let script = restored
            .world
            .rigid
            .parts
            .values()
            .find_map(|p| p.script.as_ref())
            .unwrap();
        assert_eq!((script.age, script.state, script.timer), (11, 1, 80));
        for _ in 0..79 {
            restored.advance(Input::default());
        }
        assert!(restored.world.blasts.is_empty());
        restored.advance(Input::default());
        assert!(restored.world.blasts.iter().any(|(_, r, _)| *r == 14.));
        let s = g
            .frozen
            .values_mut()
            .flatten()
            .find_map(|(p, _)| p.script.as_mut())
            .unwrap();
        s.name = "missing".into();
        bytes.clear();
        write_archive(&g, &mut bytes).unwrap();
        assert!(matches!(read_archive(&bytes[..],37),Err(e) if e.kind()==ErrorKind::Unsupported));
    }
    #[test]
    fn a_falling_stone_still_triggers_the_gate_after_a_restart() {
        let mut g = Mine::new(37);
        assert!(g.shift((HOME.0, -18)));
        g.pos = g.origin + v(360., 140.);
        g.camera = g.pos;
        g.hover = true;
        let design = engine::blueprint::Blueprint::scene(&scenes::scene(19), None).unwrap();
        design.place(&mut g.world, (160, 160), None).unwrap();
        for _ in 0..30 {
            g.advance(Input::default());
        }
        let mut bytes = Vec::new();
        write_archive(&g, &mut bytes).unwrap();
        drop(g);
        let mut g = read_archive(bytes.as_slice(), 37).unwrap();
        let gate = g.world.rigid.parts.values().find_map(|b| b.target).unwrap();
        let y = g.world.pose(gate).unwrap().pos.y;
        assert!(g.world.rigid.parts[&g.world.rigid.handle(gate).unwrap()]
            .pivot
            .is_some());
        for _ in 0..60 {
            g.advance(Input::default());
        }
        assert!(g.world.pose(gate).unwrap().pos.y > y + 10.);
    }

    #[test]
    fn snapshot_keeps_the_original_disk_and_memory_pages_after_revisiting() {
        let mut g = Mine::new(37);
        let marker = (311, 183);
        g.world.set(marker, WALL);
        g.world.heat.insert((77, 45), 1.25);
        g.travel(Region::Caldera);
        assert!(!g.blocked && g.world.heat.is_empty());
        let memory = Snapshot::capture(&g);
        let count = g.cache.keys().count();
        for _ in 0..count {
            g.cache.spill().unwrap();
        }
        let disk = Snapshot::capture(&g);
        g.home();
        assert_eq!(g.world.heat[&(77, 45)], 1.25);
        g.world.set(marker, LAMP);
        g.world.heat.clear();
        g.travel(Region::Caldera);
        assert!(!g.blocked);
        for _ in 0..count {
            g.cache.spill().unwrap();
        }
        g.home();
        assert_eq!(g.world.at(marker), LAMP);
        assert!(g.world.heat.is_empty());
        drop(g);
        for snapshot in [memory, disk] {
            let mut data = vec![];
            write_snapshot(snapshot, &mut data).unwrap();
            let mut restored = read_archive(&data[..], 37).unwrap();
            restored.home();
            assert_eq!(restored.world.at(marker), WALL);
            assert_eq!(restored.world.heat[&(77, 45)], 1.25);
            assert!(restored.frozen_heat.is_empty());
        }
    }

    #[test]
    fn heat_crosses_overlapping_windows_without_duplication() {
        let mut g = Mine::new(37);
        let samples = [
            ((0, 0), 0.5),
            ((19, 14), 0.75),
            ((20, 15), 1.1),
            ((179, 134), 1.5),
        ];
        g.world.heat.extend(samples);
        assert!(g.shift((HOME.0 + 1, HOME.1 + 1)));
        assert_eq!(
            g.world.heat,
            HashMap::from([((0, 0), 1.1), ((159, 119), 1.5)])
        );
        let mut state = State::capture(&g, g.cache.keys().collect());
        state.validate(37).unwrap();
        state.frozen_heat.get_mut(&HOME).unwrap().push(((0, 0), 1.));
        assert!(state.validate(37).is_err());
        assert!(g.shift(HOME));
        assert_eq!(g.world.heat, HashMap::from(samples));
        assert!(g.frozen_heat.is_empty());
    }

    #[test]
    fn custom_particle_keys_survive_reordering_and_missing_packs_refuse_to_open() {
        let pack = engine::materials::registry();
        let ink = pack.get("MoonInk").unwrap();
        let wax = pack.get("WaxMelt").unwrap();
        let mut g = Mine::new(37);
        g.world.add(v(317., 100.), ink);
        g.travel(Region::Caldera);
        g.world.add(v(315., 72.), wax);
        let mut snapshot = Snapshot::capture(&g);
        // Simulate a writer using the opposite numeric order of the two liquids.
        let index = |k: fluid::Kind| k as usize - KINDS.len();
        snapshot.state.material_keys.swap(index(ink), index(wax));
        let mut bytes = Vec::new();
        write_snapshot(snapshot, &mut bytes).unwrap();
        let mut restored = read_archive(&bytes[..], 37).unwrap();
        assert_eq!(restored.world.p.last().unwrap().kind, ink);
        restored.home();
        assert!(restored
            .world
            .p
            .iter()
            .any(|q| q.kind == wax && q.p.distance(v(317., 100.)) < 0.1));

        let mut snapshot = Snapshot::capture(&g);
        snapshot.state.material_keys[index(ink)] = "Missing:Liquid".into();
        bytes.clear();
        write_snapshot(snapshot, &mut bytes).unwrap();
        assert!(matches!(read_archive(&bytes[..],37),Err(e) if e.kind() == ErrorKind::Unsupported));
    }

    #[test]
    fn in_flight_player_payload_survives_checkpoint() {
        let mut g = Mine::new(37);
        g.powers.equip("glacier_bolt").unwrap();
        g.cast_with(Some(g.pos + V::X * 55.), &entities::catalog().rules);
        assert_eq!(g.powers.bolts.len(), 1);
        let mut bytes = Vec::new();
        write_archive(&g, &mut bytes).unwrap();
        let restored = read_archive(&bytes[..], 37).unwrap();
        assert_eq!(restored.powers.bolts.len(), 1);
        assert_eq!(restored.powers.bolts[0].pos, g.powers.bolts[0].pos);
        assert_eq!(restored.powers.bolts[0].material, fluid::Kind::Frost);
        assert_eq!(restored.powers.equipped().unwrap().timer, 24);
    }
    #[test]
    fn powers_and_dormant_brains_resume_without_replaying_events() {
        let mut g = Mine::new(37);
        g.powers.equip("vault").unwrap();
        g.powers.toggle("snowfall").unwrap();
        g.advance(Input {
            aim: Some(g.pos + V::X * 30.),
            ..Default::default()
        });
        let mut m = Monster::spawn(
            crate::entities::catalog().get("Seeder").unwrap(),
            g.pos - g.origin,
        );
        let brain = m.brain.as_mut().unwrap();
        brain.state = 912;
        brain.timer = 47;
        g.wildlife.mobs.push(m);
        g.travel(Region::Caldera);
        let mut bytes = Vec::new();
        write_archive(&g, &mut bytes).unwrap();
        let mut restored = read_archive(&bytes[..], 37).unwrap();
        assert_eq!(restored.powers.equipped().unwrap().timer, 60);
        assert!(restored.powers.active("snowfall"));
        restored.home();
        let brain = restored
            .wildlife
            .mobs
            .iter_mut()
            .filter_map(|m| m.brain.as_mut())
            .find(|s| s.state == 912)
            .unwrap();
        assert_eq!(brain.timer, 47);
        brain.name = "unknown_ai".into();
        restored.travel(Region::Caldera);
        bytes.clear();
        write_archive(&restored, &mut bytes).unwrap();
        assert!(matches!(read_archive(&bytes[..],37),Err(e) if e.kind()==ErrorKind::Unsupported));
    }
    #[test]
    fn classic_checkpoint_without_pack_table_loads() {
        let mut bytes = Vec::new();
        let g = Mine::new(37);
        let state = State::capture(&g, vec![]);
        let mut old = serde_json::to_value(state).unwrap();
        old.as_object_mut().unwrap().remove("material_keys");
        old.as_object_mut().unwrap().remove("powers");
        old.as_object_mut().unwrap().remove("world_key");
        bytes.extend(MAGIC);
        bytes.extend(VERSION.to_le_bytes());
        write_block(
            &mut bytes,
            &lz4_flex::compress_prepend_size(&serde_json::to_vec(&old).unwrap()),
        )
        .unwrap();
        write_block(&mut bytes, &Page::encode(&g.world.cells, &g.world.p)).unwrap();
        let restored = read_archive(&bytes[..], 37).unwrap();
        assert_eq!(restored.world.p.len(), g.world.p.len());
        assert!(restored.powers.equipped().is_none());
        assert!(!restored.powers.active("snowfall"));
    }

    #[test]
    fn mismatched_world_recipe_cannot_replace_the_current_save() {
        let root = tempfile::tempdir().unwrap();
        let (mut slot, _) = Slot::open(root.path(), 37).unwrap();
        let g = Mine::new(37);
        slot.save(&g).unwrap();
        let before = fs::read(&slot.main).unwrap();
        let mut next = Snapshot::capture(&g);
        next.state.world_key = 1;
        assert_eq!(
            slot.commit(next).unwrap_err().kind(),
            ErrorKind::Unsupported
        );
        assert_eq!(fs::read(&slot.main).unwrap(), before);
    }
    #[test]
    fn remote_machines_links_and_latest_pages_survive_travel() {
        let mut g = Mine::new(37);
        let local = v(341., 186.);
        let weight = Prop::weight(local - V::Y * 30., 26.).spawn(&mut g.world, local);
        g.world.rigid.sever(weight);
        let anchor = v(443., 100.);
        let hanging = Prop::weight(anchor, 23.).spawn(&mut g.world, anchor + V::Y * 27.);
        g.world.rigid.kick(hanging, V::X, anchor + V::Y * 27.);
        let mut wheel = Piece::new([(-1, 0), (0, 0), (1, 0)].into_iter().collect(), false);
        wheel.pivot = Some((0, 0));
        let id = wheel.id();
        let pose = Pose {
            pos: v(220., 170.),
            angle: 0.75,
            spin: 3.5,
            ..Default::default()
        };
        g.world.rigid.insert(wheel, pose);
        let mut mob = Monster::new(Species::Ox, v(398., 203.));
        mob.hp = 2;
        g.wildlife.mobs.push(mob);
        g.world.set((311, 183), WALL);
        g.world.add(v(315., 185.), Kind::Gold);
        g.travel(Region::Caldera);
        assert!(!g.blocked);
        let keg = Prop::Keg { armed: true }.spawn(&mut g.world, local);
        g.world.rigid.parts.get_mut(&keg).unwrap().target = Some(id);
        g.world.set((300, 200), WALL);
        // Force the landing to disk before making a newer edit to it.
        for _ in 0..g.active.len() {
            g.cache.spill().unwrap();
        }
        g.home();
        assert!(!g.blocked);
        // Save the Caldera from disk and the revised landing from memory.
        for _ in 0..g.active.len() {
            g.cache.spill().unwrap();
        }
        // The checkpoint must use the revised in-memory page.
        g.world.set((311, 183), LAMP);
        g.travel(Region::Pines);
        assert!(!g.blocked && g.cache.keys().next().is_some());
        let mut bytes = Vec::new();
        write_archive(&g, &mut bytes).unwrap();
        drop(g);
        let mut g = read_archive(bytes.as_slice(), 37).unwrap();
        g.travel(Region::Caldera);
        assert_eq!(g.world.at((300, 200)), WALL);
        let target = g.world.rigid.parts.values().find_map(|b| b.target).unwrap();
        assert_ne!(target, id);
        assert!(g.world.pose(target).is_none());
        g.home();
        assert_eq!(g.world.at((311, 183)), LAMP);
        assert!(g
            .world
            .p
            .iter()
            .any(|q| q.kind == Kind::Gold && q.p.distance(v(315., 185.)) < 0.1));
        assert!(g
            .wildlife
            .mobs
            .iter()
            .any(|m| m.hp == 2 && m.pos == v(398., 203.)));
        let r = &g.world.rigid;
        let h = r.handle(target).unwrap();
        let restored = r.pose(h);
        assert_eq!(r.parts[&h].pivot, Some((0, 0)));
        assert_eq!(restored.pos, pose.pos);
        assert_eq!(restored.spin, pose.spin);
        assert!((restored.angle - pose.angle).abs() < 1e-5);
        assert!(r
            .parts
            .iter()
            .any(|(&h, b)| matches!(b.prop, Some(Prop::Weight(None))) && r.pose(h).pos == local));
        assert!(r.parts.values().any(|b| b
            .prop
            .and_then(Prop::chain)
            .is_some_and(|c| c.anchor == anchor && c.links == 2)));
        assert!(g.world.apply(engine::Command::ReleaseAxle(target)));
    }

    #[test]
    fn recovers_truncation_and_never_rotates_a_bad_save() {
        let root = tempfile::tempdir().unwrap();
        let (mut slot, _) = Slot::open(root.path(), 37).unwrap();
        let mut g = Mine::new(37);
        g.health = 65;
        slot.save(&g).unwrap();
        let original = fs::read(&slot.main).unwrap();
        g.health = 19;
        slot.save(&g).unwrap();
        assert_eq!(fs::read(&slot.backup).unwrap(), original);
        fs::write(&slot.main, &original[..original.len() - 6]).unwrap();
        drop(slot);
        let (mut slot, loaded) = Slot::open(root.path(), 37).unwrap();
        assert!(slot.recovered());
        assert_eq!(loaded.unwrap().health, 65);
        slot.save(&g).unwrap();
        assert_eq!(fs::read(&slot.backup).unwrap(), original);
        let good = fs::read(&slot.main).unwrap();
        g.world.p[0].vel.x = f32::NAN;
        assert!(slot.save(&g).is_err());
        assert_eq!(fs::read(&slot.main).unwrap(), good);
        assert_eq!(fs::read(&slot.backup).unwrap(), original);
        let mut newer = good;
        newer[6] += 1;
        fs::write(&slot.main, &newer).unwrap();
        drop(slot);
        assert!(Slot::open(root.path(), 37).is_err());
        assert_eq!(fs::read(root.path().join("37.strata")).unwrap(), newer);
    }

    #[test]
    fn rejects_corrupt_data_before_play() {
        let g = Mine::new(37);
        let mut bytes = Vec::new();
        write_archive(&g, &mut bytes).unwrap();
        assert!(read_archive(bytes.as_slice(), 45).is_err());
        *bytes.last_mut().unwrap() ^= 1;
        assert!(read_archive(bytes.as_slice(), 37).is_err());
        assert!(Page::decode(&u32::MAX.to_le_bytes(), (CW, CH)).is_err());
        let mut raw = vec![AIR; AREA + 26];
        raw[AREA] = 255;
        assert!(Page::decode(&lz4_flex::compress_prepend_size(&raw), (CW, CH)).is_err());
        let mut state = State::capture(&g, vec![]);
        state.bodies[0].target = Some(usize::MAX);
        assert!(state.validate(37).is_err());
    }
}
