//! Bounded Rhai behaviors. The host calls Program::step once after World::advance.
//! Each handler gets a snapshot and a small outgoing command queue, never the world.
use crate::{fluid::LIMIT, solids::Pose, *};
use rhai::packages::{ArithmeticPackage, BasicIteratorPackage, LogicPackage, Package};
use rhai::{CallFnOptions, Dynamic, Engine, EvalAltResult, Scope, AST};
use serde::{Deserialize, Serialize};
mod actors;
pub use actors::{Director, Effect, Projectile, Role, Signals};

const MAX_ACTIVE: usize = 64;
type ResultRhai<T> = Result<T, Box<EvalAltResult>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub name: String,
    pub age: i64,
    pub state: i64,
    pub timer: i64,
    pub(crate) kicked: bool,
    #[serde(skip)]
    pub fault: Option<String>,
}

impl Instance {
    pub fn new(name: &str) -> Result<Self, String> {
        let s = Self {
            name: name.into(),
            age: 0,
            state: 0,
            timer: 0,
            kicked: false,
            fault: None,
        };
        if !s.valid() {
            return Err(format!("Invalid script name {name}"));
        }
        Ok(s)
    }
    pub fn valid(&self) -> bool {
        (1..=40).contains(&self.name.len())
            && self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !self.name.as_bytes()[0].is_ascii_digit()
            && self.age >= 0
            && self.timer >= 0
    }
}

#[derive(Clone)]
enum Action {
    Emit(Kind, usize, V, V),
    Blast(f32),
    Impulse(V),
    Remove,
    Release,
}
#[derive(Clone, Default)]
struct Frame {
    age: i64,
    state: i64,
    timer: i64,
    kicked: bool,
    impact: i64,
    player: i64,
    nearby: u64,
    pinned: bool,
    linked: bool,
    actions: Vec<Action>,
}
fn material(name: &str) -> ResultRhai<Kind> {
    materials::registry()
        .get(name)
        .ok_or_else(|| format!("Unknown material {name}").into())
}
fn emission(
    name: &str,
    count: i64,
    x: i64,
    y: i64,
    vx: i64,
    vy: i64,
) -> ResultRhai<(Kind, usize, V, V)> {
    if !(1..=32).contains(&count)
        || [x, y].iter().any(|n| n.unsigned_abs() > 48)
        || [vx, vy].iter().any(|n| n.unsigned_abs() > 120)
    {
        return Err("Invalid particle count, offset or velocity".into());
    }
    Ok((
        material(name)?,
        count as usize,
        v(x as f32, y as f32),
        v(vx as f32, vy as f32),
    ))
}
impl Frame {
    fn queue(&mut self, a: Action) -> ResultRhai<()> {
        if self.actions.len() >= 4 {
            return Err("At most four actions per tick".into());
        }
        self.actions.push(a);
        Ok(())
    }
    fn emit(&mut self, name: &str, count: i64, x: i64, y: i64, vx: i64, vy: i64) -> ResultRhai<()> {
        let (kind, n, offset, vel) = emission(name, count, x, y, vx, vy)?;
        self.queue(Action::Emit(kind, n, offset, vel))
    }
    fn blast(&mut self, radius: i64) -> ResultRhai<()> {
        if !(1..=20).contains(&radius) {
            return Err("Blast radius must be 1 to 20".into());
        }
        self.queue(Action::Blast(radius as f32))
    }
    fn impulse(&mut self, x: i64, y: i64) -> ResultRhai<()> {
        if x.unsigned_abs() > 10000 || y.unsigned_abs() > 10000 {
            return Err("Impulse exceeds 10000".into());
        }
        self.queue(Action::Impulse(v(x as f32, y as f32)))
    }
    fn near(&mut self, name: &str) -> ResultRhai<bool> {
        Ok(self.nearby & (1u64 << material(name)? as u8) != 0)
    }
}

pub struct Program {
    engine: Engine,
    ast: AST,
    names: Vec<String>,
}
impl Program {
    pub fn compile(source: &str) -> Result<Self, String> {
        if source.len() > 65536 {
            return Err("Script file exceeds 64 KiB".into());
        }
        // Build from an allowlist. The standard packages also include blocking sleep.
        let mut engine = Engine::new_raw();
        ArithmeticPackage::new().register_into_engine(&mut engine);
        BasicIteratorPackage::new().register_into_engine(&mut engine);
        LogicPackage::new().register_into_engine(&mut engine);
        engine
            .set_max_operations(1000)
            .set_max_call_levels(8)
            .set_max_variables(32)
            .set_max_functions(64)
            .set_max_expr_depths(32, 16)
            .set_max_string_size(256)
            .set_max_array_size(32)
            .set_max_map_size(16);
        for name in ["eval", "print", "debug", "timestamp", "import", "export"] {
            engine.disable_symbol(name);
        }
        actors::register(&mut engine);
        engine
            .register_type_with_name::<Frame>("Part")
            .register_get("age", |f: &mut Frame| f.age)
            .register_get_set(
                "state",
                |f: &mut Frame| f.state,
                |f: &mut Frame, n: i64| f.state = n,
            )
            .register_get_set(
                "timer",
                |f: &mut Frame| f.timer,
                |f: &mut Frame, n: i64| f.timer = n,
            )
            .register_get("impact", |f: &mut Frame| f.impact)
            .register_get("player", |f: &mut Frame| f.player)
            .register_get("kicked", |f: &mut Frame| f.kicked)
            .register_get("pinned", |f: &mut Frame| f.pinned)
            .register_get("linked", |f: &mut Frame| f.linked)
            .register_fn("near", Frame::near)
            .register_fn("emit", Frame::emit)
            .register_fn("impulse", Frame::impulse)
            .register_fn("blast", Frame::blast)
            .register_fn("release", |f: &mut Frame| f.queue(Action::Release))
            .register_fn("remove", |f: &mut Frame| f.queue(Action::Remove));
        let mut ast = engine.compile(source).map_err(|e| e.to_string())?;
        // A pack is a function library. Never run global statements on startup or on a tick.
        ast.clear_statements();
        let mut names = vec![];
        for f in ast.iter_functions() {
            if f.params.is_empty() && f.this_type.is_none() && f.access == rhai::FnAccess::Public {
                Instance::new(f.name)?;
                names.push(f.name.to_owned());
            }
        }
        if names.is_empty() {
            return Err("Define a public function with no parameters".into());
        }
        names.sort();
        Ok(Self { engine, ast, names })
    }
    pub fn names(&self) -> &[String] {
        &self.names
    }
    pub fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|s| s == name)
    }
    fn invoke(&self, name: &str, mut this: Dynamic) -> Result<Dynamic, String> {
        let options = CallFnOptions::new()
            .eval_ast(false)
            .bind_this_ptr(&mut this);
        self.engine
            .call_fn_with_options::<()>(options, &mut Scope::new(), &self.ast, name, ())
            .map_err(|e| e.to_string())?;
        Ok(this)
    }
    fn run(&self, name: &str, frame: Frame) -> Result<Frame, String> {
        let this = self.invoke(name, Dynamic::from(frame))?;
        let f = this.try_cast::<Frame>().ok_or("Cannot replace this")?;
        if f.timer < 0 {
            return Err("Negative timer".into());
        }
        Ok(f)
    }

    /// Exercise each entry point with idle and triggered inputs. This is a smoke test.
    pub fn check(&self) -> Result<(), String> {
        for name in &self.names {
            for input in [
                Frame {
                    player: -1,
                    ..Frame::default()
                },
                Frame {
                    age: 1,
                    impact: 55,
                    kicked: true,
                    linked: true,
                    pinned: true,
                    nearby: u64::MAX,
                    player: 5,
                    ..Frame::default()
                },
            ] {
                self.run(name, input).map_err(|e| format!("{name}: {e}"))?;
            }
        }
        Ok(())
    }

    /// Evaluate against one snapshot, then deliver successful command batches by object ID.
    pub fn step(&self, w: &mut World, player: Option<V>) {
        let mut ids: Vec<_> = w
            .rigid
            .parts
            .values()
            .filter(|b| b.script.as_ref().is_some_and(|s| s.fault.is_none()))
            .map(|b| b.id())
            .collect();
        if ids.is_empty() {
            return;
        }
        ids.sort_unstable();
        let mut pending = Vec::new();
        for (i, id) in ids.into_iter().enumerate() {
            let h = w.rigid.handle(id).unwrap();
            let b = &w.rigid.parts[&h];
            let s = b.script.as_ref().unwrap();
            let pose = w.rigid.pose(h);
            let target = b.target;
            let result = if i >= MAX_ACTIVE {
                Err("More than 64 active scripts".to_owned())
            } else {
                let mut frame = Frame {
                    age: s.age,
                    state: s.state,
                    timer: (s.timer - 1).max(0),
                    kicked: s.kicked,
                    player: player.map_or(-1, |p| p.distance(pose.pos).round() as i64),
                    pinned: b.pivot.is_some(),
                    linked: target
                        .and_then(|t| w.rigid.handle(t))
                        .is_some_and(|h| w.rigid.parts[&h].pivot.is_some()),
                    ..Frame::default()
                };
                for e in w.events() {
                    if let Event::Collision { a, b, speed, .. } = *e {
                        if a == id || b == Some(id) {
                            frame.impact = frame.impact.max(speed.round() as i64);
                        }
                    }
                }
                for p in &w.p {
                    if p.p.distance_squared(pose.pos) <= 100. {
                        frame.nearby |= 1u64 << p.kind as u8;
                    }
                }
                self.run(&s.name, frame)
            };
            let s = w.rigid.parts.get_mut(&h).unwrap().script.as_mut().unwrap();
            match result {
                Ok(f) => {
                    s.age = s.age.saturating_add(1);
                    s.timer = f.timer;
                    s.state = f.state;
                    s.kicked = false;
                    if !f.actions.is_empty() {
                        pending.push((id, target, pose, f.actions));
                    }
                }
                Err(e) => {
                    eprintln!("Script {} on #{} stopped: {e}", s.name, id.get());
                    s.fault = Some(e);
                }
            }
        }
        for (id, target, pose, actions) in pending {
            for action in actions {
                deliver(w, id, target, pose, action);
            }
        }
    }
}
fn deliver(w: &mut World, id: ObjectId, target: Option<ObjectId>, pose: Pose, action: Action) {
    match action {
        Action::Release => {
            if let Some(t) = target {
                w.apply(Command::ReleaseAxle(t));
            }
        }
        Action::Remove => {
            w.apply(Command::Remove(id));
        }
        Action::Impulse(impulse) => {
            w.apply(Command::Impulse {
                id,
                impulse: pose.rotate(impulse),
                point: pose.pos,
            });
        }
        Action::Blast(r) => w.cut(pose.pos, r, Tool::Blast),
        Action::Emit(kind, n, offset, vel) => spray(w, pose, kind, n, offset, vel),
    }
}
pub fn spray(w: &mut World, pose: Pose, kind: Kind, n: usize, offset: V, vel: V) {
    for i in 0..n {
        if w.p.len() >= LIMIT {
            w.overflow = true;
            break;
        }
        let d = V::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 0.65;
        let at = pose.pos + pose.rotate(offset + d);
        if w.at(cell(at)) == AIR && !w.rigid.occupied(at) {
            w.add(at, kind);
            w.p.last_mut().unwrap().vel = pose.vel + pose.rotate(vel + d * 2.);
        }
    }
}
