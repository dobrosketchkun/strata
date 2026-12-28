//! A host supplies observations and resolves requests after a successful call.
//! Creature brains, click abilities and world rules have distinct permissions.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Creature,
    Ability,
    Event,
}

#[derive(Default, Clone)]
pub struct Signals {
    pub delta: V,
    pub health: i32,
    pub grounded: bool,
    pub visible: bool,
    pub ready: bool,
    pub region: String,
    pub entered: bool,
    pub blasts: usize,
    pub kills: u32,
    pub hurt: i32,
    pub tick: usize,
}

/// A bounded player projectile. Hosts perform swept collision and apply the
/// payload on impact or expiry. Speeds use pixels per second, life uses ticks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projectile {
    pub speed: i64,
    pub gravity: i64,
    pub damage: i64,
    pub radius: i64,
    pub count: i64,
    pub life: i64,
}
impl Projectile {
    pub fn valid(&self) -> bool {
        (1..=240).contains(&self.speed)
            && (-160..=160).contains(&self.gravity)
            && (0..=100).contains(&self.damage)
            && (0..=20).contains(&self.radius)
            && (1..=32).contains(&self.count)
            && (1..=300).contains(&self.life)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Steer(V),
    Attack,
    Jet(Kind, usize, f32),
    Projectile(Kind, Projectile),
    Strike(f32),
    Boost(V),
    Heal(i32),
    Guard(u16),
    Emit(Kind, usize, V, V),
}
#[derive(Clone)]
struct Actor {
    role: Role,
    signals: Signals,
    age: i64,
    state: i64,
    timer: i64,
    queue: Vec<Effect>,
}
impl Actor {
    fn request(&mut self, effect: Effect) -> ResultRhai<()> {
        use Effect::*;
        let allowed = match effect {
            Steer(_) | Attack => self.role == Role::Creature,
            Jet(..) | Projectile(..) | Strike(_) | Boost(_) => self.role == Role::Ability,
            Heal(_) | Guard(_) => self.role != Role::Creature,
            Emit(..) => true,
        };
        if !allowed {
            return Err(format!("Action unavailable for {:?}", self.role).into());
        }
        if self.queue.len() >= 4 {
            return Err("At most four actions per call".into());
        }
        self.queue.push(effect);
        Ok(())
    }
    fn emit(&mut self, name: &str, n: i64, x: i64, y: i64, vx: i64, vy: i64) -> ResultRhai<()> {
        let (kind, n, d, vel) = emission(name, n, x, y, vx, vy)?;
        self.request(Effect::Emit(kind, n, d, vel))
    }
    fn jet(&mut self, name: &str, n: i64, speed: i64) -> ResultRhai<()> {
        let (kind, n, _, vel) = emission(name, n, 0, 0, speed, 0)?;
        self.request(Effect::Jet(kind, n, vel.x))
    }
}
fn vector(x: i64, y: i64) -> ResultRhai<V> {
    if x.unsigned_abs() > 120 || y.unsigned_abs() > 120 {
        return Err("Velocity exceeds 120".into());
    }
    Ok(v(x as f32, y as f32))
}
fn limit(value: i64, max: i64) -> ResultRhai<i64> {
    if !(1..=max).contains(&value) {
        return Err(format!("Expected a value from 1 to {max}").into());
    }
    Ok(value)
}
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Actor>("Actor")
        .register_get("age", |a: &mut Actor| a.age)
        .register_get_set(
            "state",
            |a: &mut Actor| a.state,
            |a: &mut Actor, n: i64| a.state = n,
        )
        .register_get_set(
            "timer",
            |a: &mut Actor| a.timer,
            |a: &mut Actor, n: i64| a.timer = n,
        )
        .register_get("dx", |a: &mut Actor| a.signals.delta.x.round() as i64)
        .register_get("dy", |a: &mut Actor| a.signals.delta.y.round() as i64)
        .register_get("distance", |a: &mut Actor| {
            a.signals.delta.length().round() as i64
        })
        .register_get("health", |a: &mut Actor| a.signals.health as i64)
        .register_get("grounded", |a: &mut Actor| a.signals.grounded)
        .register_get("visible", |a: &mut Actor| a.signals.visible)
        .register_get("ready", |a: &mut Actor| a.signals.ready)
        .register_get("entered", |a: &mut Actor| a.signals.entered)
        .register_get("region", |a: &mut Actor| a.signals.region.clone())
        .register_get("blasts", |a: &mut Actor| a.signals.blasts as i64)
        .register_get("kills", |a: &mut Actor| a.signals.kills as i64)
        .register_get("hurt", |a: &mut Actor| a.signals.hurt as i64)
        .register_get("tick", |a: &mut Actor| a.signals.tick as i64)
        .register_fn("steer", |a: &mut Actor, x: i64, y: i64| {
            a.request(Effect::Steer(vector(x, y)?))
        })
        .register_fn("attack", |a: &mut Actor| a.request(Effect::Attack))
        .register_fn("emit", Actor::emit)
        .register_fn("jet", Actor::jet)
        .register_fn(
            "projectile",
            |a: &mut Actor,
             name: &str,
             speed: i64,
             gravity: i64,
             damage: i64,
             radius: i64,
             count: i64,
             life: i64| {
                let payload = Projectile {
                    speed,
                    gravity,
                    damage,
                    radius,
                    count,
                    life,
                };
                if !payload.valid() {
                    return Err("Invalid projectile".into());
                }
                a.request(Effect::Projectile(material(name)?, payload))
            },
        )
        .register_fn("strike", |a: &mut Actor, r: i64| {
            a.request(Effect::Strike(limit(r, 20)? as f32))
        })
        .register_fn("boost", |a: &mut Actor, x: i64, y: i64| {
            a.request(Effect::Boost(vector(x, y)?))
        })
        .register_fn("heal", |a: &mut Actor, n: i64| {
            a.request(Effect::Heal(limit(n, 100)? as i32))
        })
        .register_fn("guard", |a: &mut Actor, n: i64| {
            a.request(Effect::Guard(limit(n, 300)? as u16))
        });
}

pub struct Director(Program);
impl Director {
    pub fn compile(source: &str) -> Result<Self, String> {
        Program::compile(source).map(Self)
    }
    pub fn contains(&self, name: &str) -> bool {
        self.0.contains(name)
    }
    pub fn names(&self) -> &[String] {
        self.0.names()
    }
    fn evaluate(&self, role: Role, s: &Instance, signals: Signals) -> Result<Actor, String> {
        let actor = Actor {
            role,
            signals,
            age: s.age,
            state: s.state,
            timer: s.timer.saturating_sub(1).max(0),
            queue: vec![],
        };
        let out = self
            .0
            .invoke(&s.name, Dynamic::from(actor))?
            .try_cast::<Actor>()
            .ok_or("Cannot replace this")?;
        if out.timer < 0 {
            return Err("Negative timer".into());
        }
        Ok(out)
    }
    /// A failed call commits neither actions nor state. Only this instance stops.
    pub fn run(&self, role: Role, s: &mut Instance, signals: Signals) -> Vec<Effect> {
        if s.fault.is_some() {
            return Vec::new();
        }
        match self.evaluate(role, s, signals) {
            Ok(out) => {
                s.state = out.state;
                s.timer = out.timer;
                s.age = s.age.saturating_add(1);
                out.queue
            }
            Err(e) => {
                eprintln!("Script {} stopped: {e}", s.name);
                s.fault = Some(e);
                Vec::new()
            }
        }
    }
    pub fn check(&self, name: &str, role: Role) -> Result<(), String> {
        let s = Instance::new(name)?;
        if !self.contains(name) {
            return Err(format!("Missing function {name}"));
        }
        for signals in [
            Signals {
                health: 100,
                region: "Pines".into(),
                ..Signals::default()
            },
            Signals {
                delta: v(18., -8.),
                health: 10,
                grounded: true,
                visible: true,
                ready: true,
                region: "Sump".into(),
                entered: true,
                blasts: 1,
                kills: 1,
                hurt: 15,
                tick: 60,
            },
        ] {
            self.evaluate(role, &s, signals)
                .map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(())
    }
}
