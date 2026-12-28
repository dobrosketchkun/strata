//! Shared simulation state and editing operations.
use crate::{fluid::*, solids::*, *};
use std::collections::HashMap;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Pour(Kind),
    Paint(u8),
    Blast,
    Chisel,
    Erase,
    Burn,
    Corrode,
}
use Tool::*;
/// Simulation policies chosen by the host when a world is created.
#[derive(Debug, Default, Clone, Copy)]
pub struct WorldOptions {
    /// Reuse terrain colliders in tiles of this size. Both axes must divide the world.
    pub tile_size: Option<Cell>,
    /// Pin rock and boundary timber where the world continues beyond the window.
    pub bedrock: bool,
    /// Clear smoke at the outer boundary.
    pub vent_smoke: bool,
    /// Create a kinematic collider with these half-extents for the host's player.
    pub player_half: Option<V>,
    /// Blasts produce fire and shockwaves and can ignite nearby powder.
    pub incendiary_blasts: bool,
}
pub struct World {
    /// Set to Some(Timings::default()) to accumulate phase times across advances.
    pub timings: Option<profile::Timings>,
    pub(crate) completed: Vec<Event>,
    before_thermal: Vec<Kind>,
    pub size: Cell,
    pub cells: Vec<u8>,
    pub p: Vec<Particle>,
    pub rigid: Rigid,
    pub params: [f32; 6],
    pub boxes: Vec<Box2>,
    pub actors: Vec<Box2>,
    pub shockwaves: Vec<(V, f32)>,
    fixed: usize,
    options: WorldOptions,
    pub tick: usize,
    pub heat: HashMap<Cell, f32>,
    pub rng: fastrand::Rng,
    solver: Solver,
    pub blasts: Vec<(V, f32, usize)>,
    pub overflow: bool,
}
impl World {
    /// Make a closed tank. The origin is at the top left and positive Y points down.
    pub fn new(size: Cell, seed: u64) -> Self {
        Self::with_options(size, seed, WorldOptions::default())
    }
    pub fn with_options(size: Cell, seed: u64, options: WorldOptions) -> Self {
        Self::with_materials(size, seed, options, materials::shared().clone())
    }
    /// Isolate a simulation with its own compiled definitions. Resolve particle
    /// IDs through this world's registry. Serialized files use the startup pack.
    pub fn with_materials(
        size: Cell,
        seed: u64,
        options: WorldOptions,
        pack: std::sync::Arc<materials::Registry>,
    ) -> Self {
        assert!(
            size.0 >= 2 && size.1 >= 2,
            "world dimensions must each be at least two pixels"
        );
        if let Some((x, y)) = options.tile_size {
            assert!(
                x > 0 && y > 0 && size.0 % x == 0 && size.1 % y == 0,
                "terrain tiles must divide the world"
            );
        }
        Self {
            timings: None,
            size,
            completed: vec![],
            before_thermal: vec![],
            cells: vec![0; (size.0 * size.1) as usize],
            p: vec![],
            rigid: Rigid::new(size, options.player_half),
            params: [96., 850., 10., 0.85, 0., 0.],
            boxes: vec![],
            actors: vec![],
            shockwaves: vec![],
            fixed: 0,
            options,
            tick: 0,
            heat: HashMap::new(),
            rng: fastrand::Rng::with_seed(seed),
            solver: Solver::with_materials(size, options.vent_smoke, pack),
            blasts: vec![],
            overflow: false,
        }
    }
    pub fn materials(&self) -> &materials::Registry {
        &self.solver.pack
    }
    pub fn at(&self, (x, y): Cell) -> u8 {
        if x < 0 || y < 0 || x >= self.size.0 || y >= self.size.1 {
            return WALL;
        }
        self.cells[(y * self.size.0 + x) as usize]
    }
    pub fn set(&mut self, (x, y): Cell, m: u8) {
        if x >= 0 && y >= 0 && x < self.size.0 && y < self.size.1 {
            self.cells[(y * self.size.0 + x) as usize] = m
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, m: u8) {
        for j in y..y + h {
            for i in x..x + w {
                self.set((i, j), m)
            }
        }
    }
    pub fn add(&mut self, pos: V, m: Kind) {
        if self.p.len() >= LIMIT {
            self.overflow = true;
            return;
        }
        let pos = (pos + v(self.rng.f32() - 0.5, self.rng.f32() - 0.5) * 0.05)
            .clamp(V::splat(0.51), xy(self.size) - V::splat(0.51));
        self.p
            .push(Particle::new_in(pos, m, self.rng.f32(), &self.solver.pack))
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, m: Kind) {
        for i in 0..(w * 100 + 107) / 108 {
            for j in 0..(h * 100 + 107) / 108 {
                self.add(xy((x, y)) + xy((i, j)) * 1.08, m)
            }
        }
    }
    /// Refresh collision geometry after a batch of direct terrain edits.
    pub fn rebuild(&mut self) {
        self.rebuild_shifted((0, 0));
    }
    /// Reuse unchanged tiles after translating the previous terrain by delta cells.
    pub fn rebuild_shifted(&mut self, delta: Cell) {
        if let Some(tile) = self.options.tile_size {
            self.rigid
                .tiled_terrain(&self.cells, self.size, tile, delta, &mut self.boxes);
        } else {
            self.boxes = mesh(self.cells.clone(), self.size, V::ZERO);
            self.rigid.terrain(&self.boxes);
        }
        self.fixed = self.boxes.len();
    }
    pub fn wall(&mut self, a: Cell, b: Cell, r: i32) {
        let (x, y) = a;
        let (dx, dy) = (b.0 - x, b.1 - y);
        if dx.abs() >= dy.abs() {
            self.rect(x.min(b.0) - r, y - r, dx.abs() + 2 * r, 2 * r, WALL)
        } else {
            self.rect(x - r, y.min(b.1) - r, 2 * r, dy.abs() + 2 * r, WALL)
        }
        self.p.retain(|q| {
            let (x, y) = cell(q.p);
            self.cells[(y * self.size.0 + x) as usize] != WALL
        });
        self.release();
        self.rebuild()
    }
    pub fn paint(&mut self, p: V, r: f32, tool: Tool) {
        if let Pour(m) = tool {
            let occupied: Cells = self
                .p
                .iter()
                .filter(|q| m != Kind::Fire || q.kind == m)
                .map(|q| cell(q.p.round()))
                .collect();
            let n = (2. * r / 1.1).ceil() as i32;
            for i in 0..n {
                for j in 0..n {
                    let d = xy((i, j)) * 1.1 - V::splat(r);
                    let c = cell((p + d).round());
                    if d.length_squared() < r * r
                        && c.0 > 0
                        && c.1 > 0
                        && self.at(c) == AIR
                        && !occupied.contains(&c)
                        && !self.rigid.occupied(xy(c))
                    {
                        self.add(xy(c), m)
                    }
                }
            }
        } else if let Paint(m) = tool {
            let (a, b) = cell(p);
            let d = r.ceil() as i32;
            for i in a - d..=a + d {
                for j in b - d..=b + d {
                    let c = (i, j);
                    if self.at(c) != WALL && center(c).distance_squared(p) <= r * r {
                        self.set(c, m)
                    }
                }
            }
            if m != WOOD {
                self.release()
            }
            self.rebuild()
        } else {
            self.cut(p, r, tool)
        }
    }
    fn mask(&self, f: impl Fn(u8) -> bool) -> Cells {
        let w = self.size.0;
        self.cells
            .iter()
            .enumerate()
            .filter(|(_, m)| f(**m))
            .map(|(i, _)| (i as i32 % w, i as i32 / w))
            .collect()
    }
    pub fn release(&mut self) {
        for g in groups(self.mask(timber)) {
            if g.iter().any(|&(x, y)| {
                y == self.size.1 - 1
                    || self.options.bedrock && (x == 0 || y == 0 || x == self.size.0 - 1)
                    || DIR.iter().any(|&(a, b)| {
                        let m = self.at((x + a, y + b));
                        m == ROCK
                            || m == ORE
                            || m == WALL && point_in(xy((x + a, y + b)), xy(self.size))
                    })
            }) {
                continue;
            }
            for &c in &g {
                self.set(c, AIR)
            }
            self.spawn(g, false, None, V::ZERO, 0., None)
        }
    }
    fn spawn(
        &mut self,
        group: Cells,
        stone: bool,
        parent: Option<(Pose, V)>,
        point: V,
        energy: f32,
        pivot: Option<Cell>,
    ) {
        let mut piece = Piece::new(group, stone);
        piece.pivot = pivot;
        let mut s = Pose {
            pos: piece.origin,
            ..Default::default()
        };
        if let Some((old, origin)) = parent {
            let d = old.rotate(piece.origin - origin);
            s = Pose {
                pos: old.pos + d,
                vel: old.velocity(d),
                ..old
            };
        }
        if energy > 0. {
            s.vel += self.kick(s.pos - point, stone, energy);
            s.spin += (self.rng.f32() - 0.5) * 0.32 * energy;
        }
        self.rigid.insert(piece, s);
    }
    fn kick(&mut self, d: V, stone: bool, e: f32) -> V {
        (d.normalize_or_zero() - V::Y * 0.35) * e * (0.55 + 0.6 * self.rng.f32())
            / if stone { 1.7 } else { 1. }
    }
    fn dust(&mut self, cells: Cells, stone: bool, parent: Option<(Pose, V)>, point: V, e: f32) {
        for c in cells {
            if self.p.len() >= LIMIT {
                self.overflow = true;
                break;
            }
            let (mut p, mut vel) = (center(c), V::ZERO);
            if let Some((s, o)) = parent {
                let d = s.rotate(p - o);
                p = s.pos + d;
                vel = s.velocity(d)
            }
            vel += self.kick(p - point, stone, e);
            self.add(p, Kind::Sand);
            let q = self.p.last_mut().unwrap();
            q.vel = vel;
            q.tag = if stone { 2 } else { 1 }
        }
    }
    fn fracture(
        &mut self,
        cells: &Cells,
        stone: bool,
        parent: Option<(Pose, V)>,
        point: V,
        r: f32,
        e: f32,
    ) -> Cells {
        let local = parent.map_or(point, |(s, o)| s.local(point) + o);
        if e == 0. {
            return cells
                .iter()
                .copied()
                .filter(|&c| center(c).distance_squared(local) <= r * r)
                .collect();
        }
        let (hit, chips, mut dust) = solids::fracture(cells, local, r, stone, &mut self.rng);
        for chip in chips {
            if self.rigid.parts.len() >= 180 {
                dust.extend(chip)
            } else {
                self.spawn(chip, stone, parent, point, e, None)
            }
        }
        self.dust(dust, stone, parent, point, e);
        hit
    }
    fn damage(&mut self, h: Handle, point: V, r: f32, e: f32, blast: bool) {
        let mut s = self.rigid.pose(h);
        let piece = &self.rigid.parts[&h];
        let d = s.pos - point;
        let local = s.local(point) + piece.origin;
        let kick = blast && d.length() < 4. * r;
        if !kick && local.distance(local.clamp(piece.min, piece.max)) > 2.6 * r {
            return;
        }
        if kick {
            let impulse = d.normalize_or_zero() * (70. - d.length() * 18. / r).max(0.);
            s.vel += impulse;
            s.spin += (-d).perp_dot(impulse) / d.length_squared().max(1.)
        }
        let piece = self.rigid.suspend(h);
        let first_child = self.rigid.pending.len();
        let stone = piece.stone;
        let parent = Some((s, piece.origin));
        let hit = self.fracture(&piece.cells, stone, parent, point, r, e);
        if hit.is_empty() {
            self.rigid.resume(piece, s);
            return;
        }
        for g in groups(&piece.cells - &hit) {
            if e > 0. && g.len() < 8 {
                self.dust(g, stone, parent, point, 0.)
            } else {
                let pivot = piece.pivot.filter(|c| g.contains(c));
                self.spawn(g, stone, parent, point, 0., pivot)
            }
        }
        let fragments = self.rigid.pending[first_child..]
            .iter()
            .filter_map(|e| match e {
                Event::Created { id } => Some(*id),
                _ => None,
            })
            .collect();
        let id = piece.id();
        self.rigid.pending.push(Event::Fractured {
            id,
            point,
            fragments,
        });
        self.rigid.pending.push(Event::Removed { id });
    }
    pub fn cut(&mut self, p: V, r: f32, tool: Tool) {
        let energy = match tool {
            Blast => 48.,
            Chisel => 12.,
            _ => 0.,
        };
        if tool == Blast {
            self.blasts.push((p, r, self.tick));
            self.rigid.pending.push(Event::Blast {
                point: p,
                radius: r,
            });
            if self.options.incendiary_blasts {
                self.shockwaves.push((p, r));
            }
            for q in &mut self.p {
                let d = q.p - p;
                q.vel += d.normalize_or_zero() * (115. - d.length() * 38. / r).max(0.);
                if self.options.incendiary_blasts && q.kind == Kind::Spark && d.length() < r + 3. {
                    q.exposure = 1.
                }
            }
        }
        if tool == Erase {
            self.p.retain(|q| q.p.distance_squared(p) > r * r)
        }
        let ids: Vec<_> = self
            .rigid
            .parts
            .iter()
            .filter(|(_, b)| tool != Burn || !b.stone)
            .map(|(&h, _)| h)
            .collect();
        for h in ids {
            self.damage(h, p, r, energy, tool == Blast)
        }
        if tool == Blast {
            let mut sever = vec![];
            for (&h, b) in &self.rigid.parts {
                if let Some(c) = b.prop.and_then(props::Prop::chain) {
                    let pose = self.rigid.pose(h);
                    let d = pose.pos + pose.rotate(props::HOOK) - c.anchor;
                    let t = ((p - c.anchor).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
                    if p.distance(c.anchor + t * d) <= r {
                        sever.push(h)
                    }
                }
            }
            for h in sever {
                self.rigid.sever(h)
            }
        }
        let mut changed = false;
        let (x, y) = cell(p);
        let reach = (r * 2.5) as i32 + 6;
        let mut wood = Cells::new();
        let mut rock = Cells::new();
        for i in (x - reach).max(0)..=(x + reach).min(self.size.0 - 1) {
            for j in (y - reach).max(0)..=(y + reach).min(self.size.1 - 1) {
                let c = (i, j);
                match self.at(c) {
                    ROCK | ORE if tool != Burn => {
                        rock.insert(c);
                    }
                    WOOD | LAMP => {
                        wood.insert(c);
                    }
                    WALL if tool == Erase && center(c).distance(p) <= r => {
                        self.set(c, AIR);
                        changed = true
                    }
                    _ => {}
                }
            }
        }
        for (cells, stone) in [(wood, false), (rock, true)] {
            if cells.is_empty() {
                continue;
            }
            let hit = if self.options.bedrock && stone && tool == Blast {
                let hit: Cells = cells
                    .into_iter()
                    .filter(|&c| center(c).distance(p) < r + self.rng.f32() * 2. - 1.)
                    .collect();
                self.dust(hit.iter().copied().step_by(4).collect(), true, None, p, 65.);
                hit
            } else {
                self.fracture(&cells, stone, None, p, r, energy)
            };
            if hit.is_empty() {
                continue;
            }
            if stone && !self.options.bedrock {
                let size = self.size;
                let anchored = |g: &Cells| {
                    g.iter()
                        .any(|&(x, y)| x == 0 || y == 0 || x == size.0 - 1 || y == size.1 - 1)
                };
                for original in groups(self.mask(|m| m == ROCK)) {
                    if original.is_disjoint(&hit) || !anchored(&original) {
                        continue;
                    }
                    for part in groups(&original - &hit) {
                        if !anchored(&part) {
                            for &c in &part {
                                self.set(c, AIR)
                            }
                            self.spawn(part, true, None, p, 0., None)
                        }
                    }
                }
            }
            for c in hit {
                self.set(c, AIR)
            }
            changed = true;
        }
        if changed {
            self.release();
            self.rebuild()
        }
        if self.options.incendiary_blasts && tool == Blast {
            for _ in 0..14 {
                let d = v(self.rng.f32() - 0.5, self.rng.f32() - 0.5) * 4.;
                self.add(p + d, Kind::Fire)
            }
        }
    }
    fn combustion(&mut self) {
        use Kind::*;
        self.heat.retain(|_, t| {
            *t -= 0.08;
            *t > 0.
        });
        let mut hot = Cells::new();
        let mut wet = Cells::new();
        let mut fuel = vec![];
        let pack = &self.solver.pack;
        for q in &self.p {
            let c = cell(q.p / 4.);
            let prop = pack.properties(q.kind);
            if prop.heat > 0. {
                hot.insert(c);
            }
            if prop.wet && q.kind != Snow {
                wet.insert(c);
            }
            if q.kind == Burning {
                fuel.push(q.p)
            }
        }
        for c in hot {
            let t = self.heat.entry(c).or_default();
            *t = (*t + 0.2).min(1.5)
        }
        for c in wet {
            self.heat.remove(&c);
        }
        self.rng.shuffle(&mut fuel);
        for &p in fuel.iter().take((1 + fuel.len() / 12).min(24)) {
            self.add(p - v(0., 1.2), Fire)
        }
        let mut points = vec![];
        for (&(x, y), &t) in &self.heat {
            if t < 1. {
                continue;
            }
            for i in x * 4 - 1..=x * 4 + 4 {
                for j in y * 4 - 1..=y * 4 + 4 {
                    let p = center((i, j));
                    if timber(self.at((i, j)))
                        || self
                            .rigid
                            .parts
                            .iter()
                            .any(|(&h, b)| !b.stone && self.rigid.contains(h, b, p))
                    {
                        points.push(p)
                    }
                }
            }
        }
        if let Some(&p) = self.rng.choice(&points) {
            self.heat.retain(|&c, _| center(c).distance(p / 4.) > 2.);
            let object =
                self.rigid.parts.iter().find_map(|(&h, b)| {
                    (!b.stone && self.rigid.contains(h, b, p)).then_some(b.id())
                });
            self.rigid.pending.push(Event::Ignited {
                object,
                fuel: Fuel::Timber,
                point: p,
            });
            self.cut(p, 2.2, Burn);
            for a in -1..=1 {
                for b in -1..=1 {
                    self.add(p + xy((a, b)), Fire)
                }
            }
        }
    }
    fn react(&mut self) {
        use Kind::*;
        self.solver.react(&mut self.p, self.tick / 4);
        if let Some(p) = self
            .p
            .iter()
            .find(|q| q.kind == Spark && q.exposure > 0.)
            .map(|q| q.p)
        {
            let mut count = 0;
            for q in self.p.iter_mut().filter(|q| q.kind == Spark) {
                let d = q.p.distance(p);
                if d < 18. {
                    q.exposure = 1.
                }
                if d < 12. {
                    self.rigid.pending.push(Event::Ignited {
                        object: None,
                        fuel: Fuel::Particle(Spark),
                        point: q.p,
                    });
                    q.kind = Fire;
                    q.life = 0.6 + self.rng.f32() * 0.9;
                    q.exposure = 0.;
                    count += 1
                }
            }
            if self.options.incendiary_blasts || count >= 8 {
                self.cut(
                    p,
                    if self.options.incendiary_blasts {
                        12.
                    } else {
                        (3. + (count as f32).sqrt()).min(13.)
                    },
                    Blast,
                )
            }
        }
        if self.tick.is_multiple_of(12) {
            let mut acid: Vec<_> = self
                .p
                .iter()
                .filter(|q| q.kind == Etch)
                .map(|q| q.p)
                .collect();
            self.rng.shuffle(&mut acid);
            'outer: for p in acid.into_iter().take(48) {
                for i in -2..=2 {
                    for j in -2..=2 {
                        let a = p + xy((i, j));
                        if p.distance(a) <= 2.
                            && (matches!(self.at(cell(a)), ROCK | WOOD | ORE | LAMP)
                                || self.rigid.occupied(a))
                        {
                            for q in &mut self.p {
                                if q.kind == Etch && q.p.distance(a) < 4. {
                                    q.kind = Smoke;
                                    q.life = 6.
                                }
                            }
                            self.cut(a, 3., Corrode);
                            break 'outer;
                        }
                    }
                }
            }
        }
    }
    /// Step one 60 Hz tick. Pass the configured player's center and velocity if present.
    pub fn advance(&mut self, player: Option<(V, V)>) {
        let mut timings = self.timings.take();
        let mut timer = profile::Timer::new(timings.as_mut());
        self.tick += 1;
        self.blasts.retain(|b| self.tick - b.2 < 19);
        self.boxes.truncate(self.fixed);
        if let Some((pos, vel)) = player {
            self.rigid.player(pos, vel);
            let mut b = Box2::fixed(
                pos,
                self.options
                    .player_half
                    .expect("configure player_half before stepping a player")
                    + v(0., 0.1),
            );
            b.vel = vel;
            self.boxes.push(b)
        }
        // A shot, fire or corrosion can remove the support itself.
        let unsupported: Vec<_> = self
            .rigid
            .parts
            .iter()
            .filter_map(|(&h, b)| {
                let c = b.prop?.chain()?;
                (self.at(cell(c.anchor)) == AIR).then_some(h)
            })
            .collect();
        for h in unsupported {
            self.rigid.sever(h)
        }
        self.boxes.extend_from_slice(&self.actors);
        self.rigid.boxes(&mut self.boxes);
        // The solver updates in place without reordering particles. Compare across
        // the three substeps before reactions or impacts change the particle list.
        self.before_thermal.clear();
        self.before_thermal.extend(self.p.iter().map(|q| q.kind));
        timer.split(|t| &mut t.setup);
        let impulses = self
            .solver
            .advance_timed(&mut self.p, &self.boxes, self.params, &mut timer);
        timer.split(|t| &mut t.integrate);
        for (&previous, q) in self.before_thermal.iter().zip(&self.p) {
            if previous != q.kind && matches!(q.kind, Kind::Fire | Kind::Burning) {
                self.rigid.pending.push(Event::Ignited {
                    object: None,
                    fuel: Fuel::Particle(previous),
                    point: q.p,
                });
            }
        }
        timer.split(|t| &mut t.reactions);
        let mut detonations = vec![];
        for (h, p, speed) in self.rigid.step(self.params[0], impulses) {
            if let Some(prop) = self.rigid.parts[&h]
                .prop
                .filter(|p| p.trigger().is_some_and(|limit| speed > limit))
            {
                detonations.push((self.rigid.pose(h).pos, prop));
                self.rigid.remove(h);
            } else {
                self.damage(h, p, (speed * 0.05).min(8.), speed * 0.23, false)
            }
        }
        // Finish handling contacts before blasts can invalidate other handles.
        for (p, prop) in detonations {
            if let props::Prop::Capsule(c) = prop {
                if c.blast > 0 {
                    self.cut(p, c.blast as f32, Blast);
                }
                for i in 0..c.count {
                    let dir = V::from_angle(i as f32 * 2.4);
                    let at = p + dir * (i as f32).sqrt() * 0.58;
                    if self.at(cell(at)) == AIR && !self.rigid.occupied(at) {
                        let n = self.p.len();
                        self.add(at, c.material);
                        if let Some(q) = self.p.get_mut(n) {
                            q.vel = dir * (18. + (i % 9) as f32 * 4.) - V::Y * 18.;
                        }
                    }
                }
            } else {
                self.cut(p, 16., Blast)
            }
        }
        timer.split(|t| &mut t.rigid);
        if self.tick.is_multiple_of(4) {
            self.react()
        }
        let pack = &self.solver.pack;
        self.p
            .retain(|q| q.life > 0. || pack.properties(q.kind).lifetime.is_none());
        if self.tick.is_multiple_of(12) {
            self.combustion()
        }
        self.completed.clear();
        std::mem::swap(&mut self.completed, &mut self.rigid.pending);
        timer.split(|t| &mut t.reactions);
        self.timings = timings;
    }
}
