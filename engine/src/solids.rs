//! Pixel geometry, joints, rigid-body contacts and fracture.
use crate::{
    fluid::{Box2, Impulses, DT},
    *,
};
use rapier2d::prelude::*;
use std::collections::{HashMap, HashSet};
pub type Cells = HashSet<Cell>;
pub type Handle = RigidBodyHandle;
pub const DIR: [Cell; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
pub fn groups(mut todo: Cells) -> Vec<Cells> {
    let mut out = vec![];
    while let Some(&c) = todo.iter().next() {
        let mut stack = vec![c];
        todo.remove(&c);
        let mut part = Cells::new();
        while let Some((x, y)) = stack.pop() {
            part.insert((x, y));
            for (a, b) in DIR {
                let q = (x + a, y + b);
                if todo.remove(&q) {
                    stack.push(q)
                }
            }
        }
        out.push(part)
    }
    out
}
pub fn mesh(mut mask: Vec<u8>, (w, h): Cell, offset: V) -> Vec<Box2> {
    let mut out = vec![];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if mask[i] == 0 {
                continue;
            }
            let mut a = 1;
            while a < 5 && x + a < w && mask[i + a as usize] != 0 {
                a += 1
            }
            let mut b = 1;
            while b < 5 && y + b < h && (0..a).all(|u| mask[i + (b * w + u) as usize] != 0) {
                b += 1
            }
            for j in 0..b {
                for k in 0..a {
                    mask[i + (j * w + k) as usize] = 0
                }
            }
            let half = xy((a, b)) * 0.5;
            out.push(Box2::fixed(xy((x, y)) + offset + half, half))
        }
    }
    out
}
pub fn fracture(
    cells: &Cells,
    point: V,
    r: f32,
    stone: bool,
    rng: &mut fastrand::Rng,
) -> (Cells, Vec<Cells>, Cells) {
    let (x, y) = cell(point.round());
    let count = |d: Cell| {
        [-7, -4, 4, 7]
            .into_iter()
            .filter(|&i| cells.contains(&(x + d.0 * i, y + d.1 * i)))
            .count()
    };
    let vertical = !stone && count((0, 1)) > count((1, 0));
    let scale = if stone {
        V::ONE
    } else if vertical {
        v(1., 0.69)
    } else {
        v(0.69, 1.)
    };
    let reach = r * if stone { 0.85 } else { 0.80 };
    let mut hit = Cells::new();
    let mut dust = Cells::new();
    let mut metric = vec![];
    for &c in cells {
        let mut d = (center(c) - point) * scale;
        let len = d.length();
        if len >= reach * (1. + 0.15 * (d.x * 1.3 + d.y * 0.56).sin() + 0.12 * (d.y * 2.37).sin()) {
            continue;
        }
        hit.insert(c);
        if len < reach * 0.32 {
            dust.insert(c);
            continue;
        }
        if !stone {
            d[vertical as usize] *= 0.48
        }
        metric.push((c, d));
    }
    metric.sort_unstable_by_key(|k| k.0);
    rng.shuffle(&mut metric);
    let n = (hit.len() / if stone { 19 } else { 42 })
        .clamp(1, 40)
        .min(metric.len());
    let mut buckets = vec![Cells::new(); n];
    for &(c, d) in &metric {
        let k = (0..n)
            .min_by_key(|&j| metric[j].1.distance_squared(d).to_bits())
            .unwrap();
        buckets[k].insert(c);
    }
    let mut pieces = vec![];
    for b in buckets {
        for part in groups(b) {
            if part.len() < 10 {
                dust.extend(part)
            } else {
                pieces.push(part)
            }
        }
    }
    (hit, pieces, dust)
}
#[derive(Default, Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub pos: V,
    pub angle: f32,
    pub vel: V,
    pub spin: f32,
}
impl Pose {
    pub fn rotate(self, d: V) -> V {
        V::from_angle(self.angle).rotate(d)
    }
    pub fn velocity(self, d: V) -> V {
        self.vel + d.perp() * self.spin
    }
    pub fn local(self, p: V) -> V {
        V::from_angle(-self.angle).rotate(p - self.pos)
    }
}
pub struct Piece {
    id: ObjectId,
    /// Optional object reference. The host decides what this connection does.
    pub target: Option<ObjectId>,
    pub prop: Option<props::Prop>,
    pub script: Option<script::Instance>,
    /// Material cell fastened to the background by a free-turning axle.
    pub pivot: Option<Cell>,
    pub cells: Cells,
    pub stone: bool,
    pub origin: V,
    pub boxes: Vec<Box2>,
    pub min: V,
    pub max: V,
}
impl Piece {
    pub fn id(&self) -> ObjectId {
        self.id
    }
    pub fn new(cells: Cells, stone: bool) -> Self {
        let origin = cells.iter().map(|&c| center(c)).sum::<V>() / cells.len() as f32;
        let min = cells.iter().fold(V::splat(f32::MAX), |a, &b| a.min(xy(b)));
        let max = cells.iter().fold(V::splat(f32::MIN), |a, &b| a.max(xy(b))) + V::ONE;
        let size = cell(max - min);
        let mut mask = vec![0; (size.0 * size.1) as usize];
        for &c in &cells {
            let (x, y) = cell(xy(c) - min);
            mask[(x + y * size.0) as usize] = 1
        }
        let boxes = mesh(mask, size, min - origin);
        Self {
            id: ObjectId::fresh(),
            target: None,
            prop: None,
            script: None,
            pivot: None,
            cells,
            stone,
            origin,
            boxes,
            min,
            max,
        }
    }
}
fn rv(x: V) -> Vector<f32> {
    vector![x.x, x.y]
}
fn gv(x: Vector<f32>) -> V {
    v(x.x, x.y)
}
fn shape(boxes: &[Box2]) -> SharedShape {
    SharedShape::compound(
        boxes
            .iter()
            .map(|b| {
                (
                    Isometry::translation(b.p.x, b.p.y),
                    SharedShape::cuboid(b.half.x, b.half.y),
                )
            })
            .collect(),
    )
}
struct TerrainChunk {
    cells: Vec<u8>,
    boxes: Vec<Box2>,
    collider: Option<ColliderHandle>,
}
pub struct Rigid {
    active: HashMap<ObjectId, Handle>,
    pub(crate) pending: Vec<Event>,
    pub parts: HashMap<Handle, Piece>,
    bodies: RigidBodySet,
    colliders: ColliderSet,
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad: BroadPhaseMultiSap,
    narrow: NarrowPhase,
    joints: ImpulseJointSet,
    ceiling: Handle,
    mounts: HashMap<Handle, ImpulseJointHandle>,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
    terrain: Vec<ColliderHandle>,
    chunks: HashMap<Cell, TerrainChunk>,
    contacts: HashSet<(ColliderHandle, ColliderHandle)>,
    player: Option<Handle>,
}
impl Rigid {
    pub fn new((w, h): Cell, player: Option<V>) -> Self {
        let mut bodies = RigidBodySet::new();
        let mut colliders = ColliderSet::new();
        let size = xy((w, h));
        for (p, d) in [
            (v(-1., size.y * 0.5), v(1., size.y)),
            (v(size.x + 1., size.y * 0.5), v(1., size.y)),
            (v(size.x * 0.5, -1.), v(size.x, 1.)),
            (v(size.x * 0.5, size.y + 1.), v(size.x, 1.)),
        ] {
            colliders.insert(
                ColliderBuilder::cuboid(d.x, d.y)
                    .translation(rv(p))
                    .friction(0.82),
            );
        }
        let player = player.map(|half| {
            let b = bodies.insert(RigidBodyBuilder::kinematic_position_based());
            colliders.insert_with_parent(ColliderBuilder::cuboid(half.x, half.y), b, &mut bodies);
            b
        });
        Self {
            ceiling: bodies.insert(RigidBodyBuilder::fixed()),
            active: HashMap::new(),
            pending: Vec::new(),
            mounts: HashMap::new(),
            parts: HashMap::new(),
            bodies,
            colliders,
            pipeline: PhysicsPipeline::new(),
            islands: IslandManager::new(),
            broad: BroadPhaseMultiSap::new(),
            narrow: NarrowPhase::new(),
            joints: ImpulseJointSet::new(),
            multi: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            terrain: vec![],
            chunks: HashMap::new(),
            contacts: HashSet::new(),
            player,
        }
    }
    pub fn terrain(&mut self, boxes: &[Box2]) {
        for h in self.terrain.drain(..) {
            self.colliders
                .remove(h, &mut self.islands, &mut self.bodies, true);
        }
        for chunk in boxes.chunks(256) {
            self.terrain.push(
                self.colliders
                    .insert(ColliderBuilder::new(shape(chunk)).friction(0.82)),
            );
        }
    }
    // Each compound shape is built in chunk-local coordinates. A camera shift
    // translates retained colliders without rebuilding their acceleration trees.
    pub(crate) fn tiled_terrain(
        &mut self,
        cells: &[u8],
        size: Cell,
        (cw, ch): Cell,
        delta: Cell,
        out: &mut Vec<Box2>,
    ) {
        let mut old = std::mem::take(&mut self.chunks);
        self.chunks.reserve(old.len());
        out.clear();
        for cy in 0..size.1 / ch {
            for cx in 0..size.0 / cw {
                let pos = (cx * cw, cy * ch);
                let prev = (pos.0 - delta.0, pos.1 - delta.1);
                let rows = cells[(pos.1 * size.0 + pos.0) as usize..]
                    .chunks(size.0 as usize)
                    .take(ch as usize)
                    .map(|row| &row[..cw as usize]);
                let cached = old.remove(&prev);
                let tile = match cached {
                    Some(tile) if rows.clone().eq(tile.cells.chunks(cw as usize)) => {
                        if pos != prev {
                            if let Some(h) = tile.collider {
                                self.colliders[h].set_translation(rv(xy(pos)));
                            }
                        }
                        tile
                    }
                    stale => {
                        if let Some(h) = stale.and_then(|t| t.collider) {
                            self.colliders
                                .remove(h, &mut self.islands, &mut self.bodies, true);
                        }
                        let mut cells = Vec::with_capacity((cw * ch) as usize);
                        for row in rows {
                            cells.extend_from_slice(row);
                        }
                        let boxes = mesh(cells.clone(), (cw, ch), V::ZERO);
                        let collider = (!boxes.is_empty()).then(|| {
                            self.colliders.insert(
                                ColliderBuilder::new(shape(&boxes))
                                    .translation(rv(xy(pos)))
                                    .friction(0.82),
                            )
                        });
                        TerrainChunk {
                            cells,
                            boxes,
                            collider,
                        }
                    }
                };
                out.extend(tile.boxes.iter().map(|b| Box2 {
                    p: b.p + xy(pos),
                    ..*b
                }));
                self.chunks.insert(pos, tile);
            }
        }
        for h in old.into_values().filter_map(|t| t.collider) {
            self.colliders
                .remove(h, &mut self.islands, &mut self.bodies, true);
        }
    }
    pub fn player(&mut self, p: V, vel: V) {
        if let Some(h) = self.player {
            self.bodies[h].set_translation(rv(p), true);
            self.bodies[h].set_linvel(rv(vel), true);
        }
    }
    pub fn handle(&self, id: ObjectId) -> Option<Handle> {
        self.active.get(&id).copied()
    }

    pub fn insert(&mut self, piece: Piece, s: Pose) -> Handle {
        self.pending.push(Event::Created { id: piece.id });
        self.resume(piece, s)
    }
    /// Restore an existing object after streaming or a collider rebuild.
    pub fn resume(&mut self, piece: Piece, s: Pose) -> Handle {
        let h = self.bodies.insert(
            RigidBodyBuilder::dynamic()
                .translation(rv(s.pos))
                .rotation(s.angle)
                .linvel(rv(s.vel))
                .angvel(s.spin)
                .ccd_enabled(true),
        );
        self.colliders.insert_with_parent(
            ColliderBuilder::new(shape(&piece.boxes))
                .friction(0.82)
                .density(if piece.stone { 2.4 } else { 0.56 }),
            h,
            &mut self.bodies,
        );
        if let Some(c) = piece.prop.and_then(props::Prop::chain) {
            let joint = RopeJointBuilder::new(c.length)
                .local_anchor1(point![c.anchor.x, c.anchor.y])
                .local_anchor2(point![props::HOOK.x, props::HOOK.y]);
            self.mounts
                .insert(h, self.joints.insert(self.ceiling, h, joint, true));
        }
        if let Some(cell) = piece.pivot {
            let local = center(cell) - piece.origin;
            let anchor = s.pos + s.rotate(local);
            let joint = RevoluteJointBuilder::new()
                .local_anchor1(point![anchor.x, anchor.y])
                .local_anchor2(point![local.x, local.y]);
            self.mounts
                .insert(h, self.joints.insert(self.ceiling, h, joint, true));
            self.bodies[h].set_angular_damping(0.18);
        }
        self.active.insert(piece.id, h);
        self.parts.insert(h, piece);
        h
    }
    pub fn remove(&mut self, h: Handle) -> Piece {
        let piece = self.suspend(h);
        self.pending.push(Event::Removed { id: piece.id });
        piece
    }
    /// Temporarily detach without ending the lifetime of the object.
    pub fn suspend(&mut self, h: Handle) -> Piece {
        self.active.remove(&self.parts[&h].id);
        self.mounts.remove(&h);
        self.bodies.remove(
            h,
            &mut self.islands,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multi,
            true,
        );
        self.parts.remove(&h).unwrap()
    }
    pub(crate) fn release_axle(&mut self, h: Handle) -> bool {
        let piece = self.parts.get_mut(&h).unwrap();
        if piece.pivot.take().is_none() {
            return false;
        }
        let joint = self.mounts.remove(&h).expect("mounted axle");
        self.joints.remove(joint, true);
        self.bodies[h].set_angular_damping(0.);
        self.bodies[h].wake_up(true);
        self.pending.push(Event::AxleReleased { id: piece.id });
        true
    }
    pub(crate) fn impulse(&mut self, h: Handle, impulse: V, point: V) {
        self.bodies[h].apply_impulse_at_point(rv(impulse), point![point.x, point.y], true)
    }
    pub fn sever(&mut self, h: Handle) {
        if self.parts[&h].pivot.is_some() {
            return;
        }
        if let Some(j) = self.mounts.remove(&h) {
            self.joints.remove(j, true);
            self.parts.get_mut(&h).unwrap().prop = Some(props::Prop::Weight(None));
        }
    }
    pub fn kick(&mut self, h: Handle, dir: V, contact: V) {
        let piece = self.parts.get_mut(&h).unwrap();
        if let Some(script) = &mut piece.script {
            script.kicked = true;
        }
        let mut snap = false;
        let speed = match &mut piece.prop {
            Some(props::Prop::Capsule(c)) => {
                c.armed = true;
                c.kick as f32
            }
            Some(props::Prop::Keg { armed }) => {
                *armed = true;
                94.
            }
            Some(props::Prop::Weight(Some(c))) => {
                c.links -= 1;
                snap = c.links == 0;
                if snap {
                    68.
                } else {
                    37.
                }
            }
            Some(props::Prop::Weight(None)) => 54.,
            _ => (550. / (piece.cells.len() as f32).sqrt()).clamp(14., 80.),
        };
        if snap {
            self.sever(h)
        }
        let b = &mut self.bodies[h];
        let impulse = rv(dir * speed) * b.mass();
        let p = gv(*b.translation()).lerp(contact, 0.28);
        b.apply_impulse_at_point(impulse, point![p.x, p.y], true);
    }
    pub fn translate(&mut self, h: Handle, p: V) {
        let delta = p - gv(*self.bodies[h].translation());
        if let Some(props::Prop::Weight(Some(c))) = &mut self.parts.get_mut(&h).unwrap().prop {
            c.anchor += delta;
        }
        if let Some(&joint) = self.mounts.get(&h) {
            let data = &mut self.joints.get_mut(joint).unwrap().data;
            let anchor = data.local_anchor1() + rv(delta);
            data.set_local_anchor1(anchor);
        }
        self.bodies[h].set_translation(rv(p), true)
    }
    pub fn pose(&self, h: Handle) -> Pose {
        let b = &self.bodies[h];
        Pose {
            pos: gv(*b.translation()),
            angle: b.rotation().angle(),
            vel: gv(*b.linvel()),
            spin: b.angvel(),
        }
    }
    pub fn platform(&self, feet: V, drop: f32) -> Option<f32> {
        let start = feet.y - 0.3;
        let mut result = None;
        for h in self.parts.keys() {
            let body = &self.bodies[*h];
            let shape = self.colliders[body.colliders()[0]].shape();
            for dx in [-1.8, 0., 1.8] {
                let ray = Ray::new(point![feet.x + dx, start], vector![0., 1.]);
                if let Some(hit) =
                    shape.cast_ray_and_get_normal(body.position(), &ray, drop + 0.45, false)
                {
                    if hit.normal.y < -0.5 {
                        let y = start + hit.time_of_impact;
                        result = Some(result.map_or(y, |prev: f32| prev.min(y)));
                    }
                }
            }
        }
        result
    }
    pub fn occupied(&self, p: V) -> bool {
        self.parts.iter().any(|(&h, b)| self.contains(h, b, p))
    }
    pub fn contains(&self, h: Handle, piece: &Piece, p: V) -> bool {
        let body = &self.bodies[h];
        let d = p - gv(*body.translation());
        if d.length_squared() > (piece.max - piece.min).length_squared() {
            return false;
        }
        let local = gv(body.rotation().inverse_transform_vector(&rv(d))) + piece.origin;
        piece.cells.contains(&cell(local))
    }
    pub fn boxes(&self, out: &mut Vec<Box2>) {
        for (&h, piece) in &self.parts {
            let s = self.pose(h);
            let axis = V::from_angle(s.angle);
            for b in &piece.boxes {
                let d = axis.rotate(b.p);
                out.push(Box2 {
                    p: s.pos + d,
                    axis,
                    vel: s.velocity(d),
                    owner: Some(h),
                    half: b.half,
                })
            }
        }
    }
    pub fn step(&mut self, g: f32, impulses: Impulses) -> Vec<(Handle, V, f32)> {
        if self.parts.is_empty() {
            return vec![];
        }
        for (h, f, p) in impulses {
            if let Some(b) = self.bodies.get_mut(h) {
                b.apply_impulse_at_point(rv(f), point![p.x, p.y], true)
            }
        }
        let mut hits: HashMap<Handle, (V, f32)> = HashMap::new();
        let params = IntegrationParameters {
            dt: DT,
            length_unit: 5.,
            ..Default::default()
        };
        for &h in self.parts.keys() {
            let b = &mut self.bodies[h];
            if !b.is_sleeping() {
                b.set_linvel(rv(gv(*b.linvel()).clamp_length_max(100.)), false);
                b.set_angvel(b.angvel().clamp(-8., 8.), false)
            }
        }
        for _ in 0..3 {
            let before: HashMap<_, _> = self.parts.keys().map(|&h| (h, self.pose(h))).collect();
            self.pipeline.step(
                &vector![0., g],
                &params,
                &mut self.islands,
                &mut self.broad,
                &mut self.narrow,
                &mut self.bodies,
                &mut self.colliders,
                &mut self.joints,
                &mut self.multi,
                &mut self.ccd,
                None,
                &(),
                &(),
            );
            let mut touching = HashSet::new();
            for pair in self
                .narrow
                .contact_pairs()
                .filter(|p| p.has_any_active_contact)
            {
                // A beam pivots rapidly when one end lands. Only a new collision
                // can fracture it, not later contacts on the same surface.
                let pair_id = (pair.collider1, pair.collider2);
                touching.insert(pair_id);
                if self.contacts.contains(&pair_id) {
                    continue;
                }
                let mut strongest = None;
                let mut peak = 0.;
                for manifold in &pair.manifolds {
                    let m = &manifold.data;
                    let Some(contact) = m.solver_contacts.first() else {
                        continue;
                    };
                    let point = gv(contact.point.coords);
                    let ids = [m.rigid_body1, m.rigid_body2];
                    let [a, b] = ids.map(|h| {
                        h.and_then(|k| before.get(&k))
                            .map_or(V::ZERO, |s| s.velocity(point - s.pos))
                    });
                    let inv: f32 = ids
                        .into_iter()
                        .flatten()
                        .filter(|h| before.contains_key(h))
                        .map(|h| 1. / self.bodies[h].mass())
                        .sum();
                    let closing = (a - b).dot(gv(m.normal));
                    if closing > peak {
                        let mut objects = ids
                            .into_iter()
                            .flatten()
                            .filter_map(|h| self.parts.get(&h).map(Piece::id));
                        if let Some(first) = objects.next() {
                            peak = closing;
                            strongest = Some(Event::Collision {
                                a: first,
                                b: objects.next(),
                                point,
                                speed: closing,
                            });
                        }
                    }
                    let speed = closing * (1. / (28. * inv)).sqrt().min(1.);
                    for h in ids.into_iter().flatten() {
                        if let Some(piece) = self.parts.get(&h) {
                            let detonates = piece
                                .prop
                                .and_then(props::Prop::trigger)
                                .is_some_and(|limit| speed > limit)
                                // Static terrain and a missing player both have no body.
                                && self.player.is_none_or(|player| !ids.contains(&Some(player)));
                            if detonates
                                || (piece.cells.len() >= 50
                                    && speed > if piece.stone { 90. } else { 98. })
                            {
                                let entry = hits.entry(h).or_default();
                                if speed > entry.1 {
                                    *entry = (point, speed)
                                }
                            }
                        }
                    }
                }
                if let Some(event) = strongest {
                    self.pending.push(event)
                }
            }
            self.contacts = touching;
        }
        hits.into_iter().map(|(h, (p, s))| (h, p, s)).collect()
    }
}
