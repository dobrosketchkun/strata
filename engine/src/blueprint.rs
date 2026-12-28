//! Versioned authoring data shared by the lab and the game. A blueprint owns
//! geometry, never live handles. Each placement constructs fresh bodies and joints.
use crate::{
    fluid::{Particle, LIMIT},
    solids::{self, Piece, Pose},
    *,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub origin: Cell,
    pub size: Cell,
}
impl Area {
    pub fn between(a: Cell, b: Cell) -> Self {
        let origin = (a.0.min(b.0), a.1.min(b.1));
        let size = ((a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1);
        Self { origin, size }
    }
    pub fn contains(self, p: V) -> bool {
        point_in(p - xy(self.origin), xy(self.size))
    }
    fn fits(self, size: Cell) -> bool {
        self.size.0 > 0
            && self.size.1 > 0
            && self.origin.0 >= 0
            && self.origin.1 >= 0
            && self.origin.0 <= size.0 - self.size.0
            && self.origin.1 <= size.1 - self.size.1
    }
    fn body(self, b: &Piece, pose: Pose) -> (bool, bool) {
        let mut inside = false;
        let mut outside = false;
        for &c in &b.cells {
            if self.contains(pose.pos + pose.rotate(center(c) - b.origin)) {
                inside = true
            } else {
                outside = true
            }
            if inside && outside {
                break;
            }
        }
        (inside, outside)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
enum Tile {
    Stone,
    Timber,
    Ore,
    Lamp,
    Wall,
}
impl Tile {
    fn id(self) -> u8 {
        match self {
            Self::Stone => ROCK,
            Self::Timber => WOOD,
            Self::Ore => ORE,
            Self::Lamp => LAMP,
            Self::Wall => WALL,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Body {
    // A live move keeps identity. Copies and files use local references instead.
    #[serde(skip)]
    source_id: Option<ObjectId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<usize>,
    // Original, unrotated material coordinates for fracture and axle attachment.
    cells: Vec<Cell>,
    stone: bool,
    pivot: Option<Cell>,
    pose: Pose,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prop: Option<props::Prop>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    script: Option<script::Instance>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Blueprint {
    version: u32,
    size: Cell,
    terrain: Vec<(Cell, Tile)>,
    particles: Vec<Particle>,
    bodies: Vec<Body>,
    /// Scene settings are absent on portable selections.
    settings: Option<[f32; 6]>,
    spawn: Option<Cell>,
}

// Particle serialization resolves slots through the startup registry. A draft
// can add or reorder slots, so check them before crossing that boundary.
fn check_materials(w: &World, particles: &[Particle]) -> Result<(), &'static str> {
    let active = materials::registry();
    let local = w.materials();
    if !std::ptr::eq(active, local) {
        for p in particles {
            let slot = p.kind as usize;
            let a = active.materials().get(slot);
            let b = local.materials().get(slot);
            if !matches!((a, b), (Some(a), Some(b)) if a.id == b.id && a.phase == b.phase) {
                return Err("Blueprint material differs from the startup pack");
            }
        }
    }
    Ok(())
}
impl Blueprint {
    pub fn scripts(&self) -> impl Iterator<Item = &str> {
        self.bodies
            .iter()
            .filter_map(|b| b.script.as_ref().map(|s| s.name.as_str()))
    }
    pub fn size(&self) -> Cell {
        self.size
    }
    pub fn spawn(&self) -> Option<Cell> {
        self.spawn
    }
    pub fn is_scene(&self) -> bool {
        self.settings.is_some()
    }
    pub fn is_empty(&self) -> bool {
        self.terrain.is_empty() && self.particles.is_empty() && self.bodies.is_empty()
    }
    pub fn scene(w: &World, spawn: Option<Cell>) -> Result<Self, &'static str> {
        let mut bp = Self::capture(
            w,
            Area {
                origin: (0, 0),
                size: w.size,
            },
        )?;
        bp.settings = Some(w.params);
        bp.spawn = spawn;
        Ok(bp)
    }
    pub fn capture(w: &World, area: Area) -> Result<Self, &'static str> {
        if !area.fits(w.size) {
            return Err("Selection outside world");
        }
        let offset = xy(area.origin);
        let mut terrain = vec![];
        for y in 0..area.size.1 {
            for x in 0..area.size.0 {
                let t = match w.at((x + area.origin.0, y + area.origin.1)) {
                    AIR => continue,
                    ROCK => Tile::Stone,
                    WOOD => Tile::Timber,
                    ORE => Tile::Ore,
                    LAMP => Tile::Lamp,
                    WALL => Tile::Wall,
                    _ => return Err("Unknown terrain material"),
                };
                terrain.push(((x, y), t));
            }
        }
        let particles: Vec<_> =
            w.p.iter()
                .copied()
                .filter(|q| area.contains(q.p))
                .map(|mut q| {
                    q.p -= offset;
                    q
                })
                .collect();
        check_materials(w, &particles)?;
        let mut bodies = vec![];
        for (&h, b) in &w.rigid.parts {
            let mut pose = w.rigid.pose(h);
            let (inside, outside) = area.body(b, pose);
            if !inside {
                continue;
            }
            if outside {
                return Err("Include the whole moving part in the selection");
            }
            let mut prop = b.prop;
            if prop
                .and_then(props::Prop::chain)
                .is_some_and(|c| !area.contains(c.anchor))
            {
                return Err("Include the chain anchor in the selection");
            }
            if let Some(p) = &mut prop {
                p.map_anchor(|a| a - offset);
            }
            pose.pos -= offset;
            let mut cells: Vec<_> = b.cells.iter().copied().collect();
            cells.sort_unstable();
            bodies.push(Body {
                source_id: Some(b.id()),
                target: None,
                pose,
                cells,
                stone: b.stone,
                pivot: b.pivot,
                prop,
                script: b.script.clone(),
            });
        }
        let indices: std::collections::HashMap<_, _> = bodies
            .iter()
            .enumerate()
            .map(|(i, b)| (b.source_id.unwrap(), i))
            .collect();
        for body in &mut bodies {
            let h = w.rigid.handle(body.source_id.unwrap()).unwrap();
            body.target = w.rigid.parts[&h]
                .target
                .and_then(|id| indices.get(&id).copied());
        }
        Ok(Self {
            version: 1,
            size: area.size,
            terrain,
            particles,
            bodies,
            settings: None,
            spawn: None,
        })
    }

    /// Rotate about the selection center. Body cells and pivots stay in material space.
    pub fn rotate(&mut self) {
        let height = self.size.1;
        let turn = |(x, y): Cell| (height - 1 - y, x);
        for (c, _) in &mut self.terrain {
            *c = turn(*c)
        }
        self.spawn = self.spawn.map(turn);
        self.size = (height, self.size.0);
        let offset = v(height as f32, 0.);
        for q in &mut self.particles {
            q.p = (offset + q.p.perp()).clamp(V::ZERO, xy(self.size) - V::splat(0.0001));
            q.vel = q.vel.perp();
        }
        for b in &mut self.bodies {
            b.pose.pos = offset + b.pose.pos.perp();
            b.pose.vel = b.pose.vel.perp();
            b.pose.angle += std::f32::consts::FRAC_PI_2;
            if let Some(prop) = &mut b.prop {
                prop.map_anchor(|a| {
                    let support = turn(cell(a));
                    let rotated = offset + a.perp();
                    rotated.clamp(xy(support), xy(support) + V::splat(0.9999))
                });
            }
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate().map_err(str::to_owned)?;
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bp: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        bp.validate().map_err(str::to_owned)?;
        Ok(bp)
    }
    fn validate(&self) -> Result<(), &'static str> {
        let (width, height) = self.size;
        if self.version != 1 {
            return Err("Unsupported blueprint version");
        }
        if !(1..=1024).contains(&width)
            || !(1..=1024).contains(&height)
            || self.terrain.len() > (width * height) as usize
            || self.particles.len() > LIMIT
            || self.bodies.len() > 1024
        {
            return Err("Invalid blueprint dimensions or counts");
        }
        let within = |c| point_in(center(c), xy(self.size));
        if self.terrain.iter().any(|&(c, _)| !within(c))
            || self.spawn.is_some_and(|p| !within(p))
            || self
                .settings
                .is_some_and(|s| s.iter().any(|f| !f.is_finite() || f.abs() > 10000.))
        {
            return Err("Invalid scene settings or terrain");
        }
        for p in &self.particles {
            if !point_in(p.p, xy(self.size))
                || !p.vel.is_finite()
                || !p.life.is_finite()
                || !p.exposure.is_finite()
                || p.vel.length() > 10000.
                || p.life.abs() > 1000.
                || (p.kind.grain() && !(0.0..=0.1).contains(&p.life))
                || p.tag > 7
            {
                return Err("Invalid particle data");
            }
        }
        let mut budget = 4_000_000;
        for (index, b) in self.bodies.iter().enumerate() {
            if b.target
                .is_some_and(|i| i >= self.bodies.len() || i == index)
            {
                return Err("Invalid object link");
            }
            if b.cells.is_empty()
                || b.script.as_ref().is_some_and(|s| !s.valid())
                || b.prop.is_some_and(|p| {
                    !p.valid()
                        || p.chain().is_some_and(|c| {
                            b.pivot.is_some() || !point_in(c.anchor, xy(self.size))
                        })
                })
                || b.cells.len() > 1_048_576
                || b.cells
                    .iter()
                    .any(|&(x, y)| x.abs_diff(0) > 1024 || y.abs_diff(0) > 1024)
                || b.pivot.is_some_and(|p| !b.cells.contains(&p))
                || !b.pose.angle.is_finite()
                || !b.pose.spin.is_finite()
                || !b.pose.vel.is_finite()
                || !point_in(b.pose.pos, xy(self.size))
                || b.pose.vel.length() > 10000.
                || b.pose.spin.abs() > 1000.
            {
                return Err("Invalid rigid body");
            }
            let mut lo = V::splat(f32::MAX);
            let mut hi = V::splat(f32::MIN);
            let mut origin = V::ZERO;
            for &c in &b.cells {
                lo = lo.min(xy(c));
                hi = hi.max(xy(c));
                origin += center(c);
            }
            let dim = hi - lo + V::ONE;
            budget -= (dim.x * dim.y) as i32;
            if budget < 0
                || b.cells.iter().copied().collect::<solids::Cells>().len() != b.cells.len()
            {
                return Err("Invalid body geometry");
            }
            origin /= b.cells.len() as f32;
            if b.cells.iter().any(|&c| {
                !point_in(
                    b.pose.pos + b.pose.rotate(center(c) - origin),
                    xy(self.size),
                )
            }) {
                return Err("Moving part extends beyond the selection");
            }
        }
        Ok(())
    }

    /// Instantiate a lab scene, or a tank the size of this part for a preview.
    pub fn instantiate(&self) -> World {
        let mut w = World::new((self.size.0.max(3), self.size.1.max(3)), 7);
        if let Some(params) = self.settings {
            w.params = params
        }
        self.insert(&mut w, (0, 0), false);
        w
    }
    fn insert(&self, w: &mut World, at: Cell, moving: bool) {
        for &((x, y), t) in &self.terrain {
            w.set((at.0 + x, at.1 + y), t.id());
        }
        w.p.extend(self.particles.iter().copied().map(|mut q| {
            q.p += xy(at);
            q
        }));
        let mut handles = Vec::with_capacity(self.bodies.len());
        for b in &self.bodies {
            let mut pose = b.pose;
            pose.pos += xy(at);
            if moving {
                let h = w.rigid.handle(b.source_id.unwrap()).unwrap();
                let mut piece = w.rigid.suspend(h);
                piece.prop = b.prop;
                if let Some(p) = &mut piece.prop {
                    p.map_anchor(|a| a + xy(at));
                }
                w.rigid.resume(piece, pose);
            } else {
                let mut piece = Piece::new(b.cells.iter().copied().collect(), b.stone);
                piece.script.clone_from(&b.script);
                piece.pivot = b.pivot;
                piece.prop = b.prop;
                if let Some(p) = &mut piece.prop {
                    p.map_anchor(|a| a + xy(at));
                }
                handles.push(w.rigid.insert(piece, pose));
            }
        }
        for (&h, b) in handles.iter().zip(&self.bodies) {
            if let Some(i) = b.target {
                let target = w.rigid.parts[&handles[i]].id();
                w.rigid.parts.get_mut(&h).unwrap().target = Some(target);
            }
        }
        w.rebuild();
    }

    /// Check the entire operation before removing any source or destination cells.
    pub fn check_placement(
        &self,
        w: &World,
        at: Cell,
        source: Option<Area>,
    ) -> Result<(), &'static str> {
        check_materials(w, &self.particles)?;
        let dst = Area {
            origin: at,
            size: self.size,
        };
        if !dst.fits(w.size) {
            return Err("Outside the world");
        }
        if source.is_some_and(|a| !a.fits(w.size)) {
            return Err("Invalid source area");
        }
        let mut moving = 0;
        for (&h, b) in &w.rigid.parts {
            let pose = w.rigid.pose(h);
            if let Some(a) = source {
                match a.body(b, pose) {
                    (true, false) if self.bodies.iter().any(|s| s.source_id == Some(b.id())) => {
                        moving += 1;
                        continue;
                    }
                    (true, _) => return Err("Selection changed. Select these parts again."),
                    _ => {}
                }
            }
            if dst.body(b, pose).0
                || b.prop
                    .and_then(props::Prop::chain)
                    .is_some_and(|c| dst.contains(c.anchor))
            {
                return Err("Blocked by another moving part");
            }
        }
        if source.is_some() && moving != self.bodies.len() {
            return Err("A selected part moved or broke");
        }
        if w.p.len() + self.particles.len() > LIMIT {
            let remaining =
                w.p.iter()
                    .filter(|q| !dst.contains(q.p) && !source.is_some_and(|a| a.contains(q.p)))
                    .count();
            if remaining + self.particles.len() > LIMIT {
                return Err("Particle capacity exceeded");
            }
        }
        Ok(())
    }

    /// Replace the rectangle including its air. A move also clears the original selection.
    pub fn place(&self, w: &mut World, at: Cell, source: Option<Area>) -> Result<(), &'static str> {
        self.check_placement(w, at, source)?;
        if let Some(a) = source {
            a.clear_material(w);
        }
        let dst = Area {
            origin: at,
            size: self.size,
        };
        dst.clear_material(w);
        self.insert(w, at, source.is_some());
        Ok(())
    }
}

impl Area {
    fn clear_material(self, w: &mut World) {
        w.rect(self.origin.0, self.origin.1, self.size.0, self.size.1, AIR);
        w.p.retain(|q| !self.contains(q.p));
        w.heat.retain(|&c, _| !self.contains(center(c) * 4.));
    }
    pub fn clear(self, w: &mut World) -> Result<(), &'static str> {
        if !self.fits(w.size) {
            return Err("Outside the world");
        }
        let mut remove = vec![];
        for (&h, b) in &w.rigid.parts {
            match self.body(b, w.rigid.pose(h)) {
                (true, true) => return Err("Selection cuts through a moving part"),
                (true, false) => remove.push(h),
                _ => {}
            }
        }
        for h in remove {
            w.rigid.remove(h);
        }
        self.clear_material(w);
        w.rebuild();
        Ok(())
    }
}
