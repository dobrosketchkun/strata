//! Visual actions compile once to the same commands used by scripted abilities.
use super::*;
use engine::script::Projectile;
use fluid::Kind;

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Trigger {
    Cast,
    Interval,
    Blast,
    Kill,
    Hurt,
    Enter,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    cooldown: i64,
    trigger: Trigger,
    effects: Vec<Action>,
}
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Action {
    Projectile {
        material: String,
        speed: i64,
        gravity: i64,
        damage: i64,
        radius: i64,
        count: i64,
        life: i64,
    },
    Jet {
        material: String,
        count: i64,
        speed: i64,
    },
    Strike {
        radius: i64,
    },
    Emit {
        material: String,
        count: i64,
        x: i64,
        y: i64,
        vx: i64,
        vy: i64,
    },
    Boost {
        x: i64,
        y: i64,
    },
    Guard {
        ticks: i64,
    },
    Heal {
        amount: i64,
    },
}
impl Action {
    fn compile(self) -> Result<Effect, String> {
        let kind = |name: &str| {
            engine::materials::registry()
                .get(name)
                .ok_or_else(|| format!("Unknown material {name}"))
        };
        let count_ok = |n| (1..=32).contains(&n);
        let velocity = |x: i64| x.unsigned_abs() <= 120;
        use Action::*;
        Ok(match self {
            Projectile {
                material,
                speed,
                gravity,
                damage,
                radius,
                count,
                life,
            } => {
                let spec = engine::script::Projectile {
                    speed,
                    gravity,
                    damage,
                    radius,
                    count,
                    life,
                };
                if !spec.valid() {
                    return Err("Invalid projectile settings".into());
                }
                Effect::Projectile(kind(&material)?, spec)
            }
            Jet {
                material,
                count,
                speed,
            } if count_ok(count) && velocity(speed) => {
                Effect::Jet(kind(&material)?, count as usize, speed as f32)
            }
            Strike { radius } if (1..=20).contains(&radius) => Effect::Strike(radius as f32),
            Emit {
                material,
                count,
                x,
                y,
                vx,
                vy,
            } if count_ok(count)
                && x.unsigned_abs() <= 48
                && y.unsigned_abs() <= 48
                && velocity(vx)
                && velocity(vy) =>
            {
                Effect::Emit(
                    kind(&material)?,
                    count as usize,
                    v(x as f32, y as f32),
                    v(vx as f32, vy as f32),
                )
            }
            Boost { x, y } if velocity(x) && velocity(y) => Effect::Boost(v(x as f32, y as f32)),
            Heal { amount } if (1..=100).contains(&amount) => Effect::Heal(amount as i32),
            Guard { ticks } if (1..=300).contains(&ticks) => Effect::Guard(ticks as u16),
            _ => return Err("Effect settings out of range".into()),
        })
    }
}

#[derive(Deserialize)]
#[serde(try_from = "Definition")]
pub(super) struct Recipe {
    cooldown: i64,
    trigger: Trigger,
    effects: Vec<Effect>,
}
impl TryFrom<Definition> for Recipe {
    type Error = String;
    fn try_from(d: Definition) -> Result<Self, String> {
        if !(1..=3600).contains(&d.cooldown) || !(1..=4).contains(&d.effects.len()) {
            return Err("Use 1 to 4 effects and a cooldown of 1 to 3600 ticks".into());
        }
        let effects = d
            .effects
            .into_iter()
            .map(Action::compile)
            .collect::<Result<Vec<_>, _>>()?;
        if d.trigger != Trigger::Cast
            && effects
                .iter()
                .any(|e| !matches!(e, Effect::Guard(_) | Effect::Heal(_) | Effect::Emit(..)))
        {
            return Err("Events can only emit, heal or guard".into());
        }
        Ok(Self {
            effects,
            trigger: d.trigger,
            cooldown: d.cooldown,
        })
    }
}
impl Recipe {
    pub(super) fn is_cast(&self) -> bool {
        self.trigger == Trigger::Cast
    }
    pub(super) fn run(&self, s: &mut Instance, signals: &Signals) -> Vec<Effect> {
        s.age = s.age.saturating_add(1);
        if !self.is_cast() {
            s.timer = (s.timer - 1).max(0)
        }
        let ready = match self.trigger {
            Trigger::Cast | Trigger::Interval => true,
            Trigger::Blast => signals.blasts > 0,
            Trigger::Kill => signals.kills > 0,
            Trigger::Hurt => signals.hurt > 0,
            Trigger::Enter => signals.entered,
        };
        if !ready || s.timer != 0 {
            return vec![];
        }
        s.timer = self.cooldown;
        self.effects.clone()
    }
}

const LIMIT: usize = 64;
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bolt {
    // World coordinates survive streaming window shifts.
    pub pos: V,
    pub vel: V,
    pub material: Kind,
    spec: Projectile,
    remaining: i64,
}
impl Bolt {
    fn valid(&self) -> bool {
        self.pos.is_finite()
            && self.vel.is_finite()
            && self.vel.length() <= 1100.
            && self.spec.valid()
            && (1..=self.spec.life).contains(&self.remaining)
    }
}
impl Powers {
    pub(super) fn bolts_valid(&self) -> bool {
        self.bolts.len() <= LIMIT && self.bolts.iter().all(Bolt::valid)
    }
    pub(super) fn launch(&mut self, center: V, aim: V, material: Kind, spec: Projectile) {
        if self.bolts.len() < LIMIT {
            self.bolts.push(Bolt {
                pos: center,
                vel: (aim - center).normalize_or_zero() * spec.speed as f32,
                material,
                spec,
                remaining: spec.life,
            });
        }
    }
}
impl Mine {
    pub(crate) fn move_bolts(&mut self) {
        let w = &mut self.world;
        let mobs = &mut self.wildlife.mobs;
        self.powers.bolts.retain_mut(|b| {
            let mut local = b.pos - self.origin;
            if !point_in(local, xy(w.size)) {
                return false;
            }
            b.vel.y += b.spec.gravity as f32 / 60.;
            b.remaining -= 1;
            let steps = (b.vel.length() / 30.).ceil().max(1.) as usize;
            let delta = b.vel / (60. * steps as f32);
            // Find the first non-gas particle along the entire sweep. Compare
            // its distance against cover and actors before applying damage.
            let segment = delta * steps as f32;
            let inv = 1. / segment.length_squared().max(1e-6);
            let reach = (segment.length() + 1.2).powi(2);
            let mut contact = 2.;
            for q in &w.p {
                let rel = q.p - local;
                if rel.length_squared() > reach {
                    continue;
                }
                if w.materials().properties(q.kind).phase == engine::materials::Phase::Gas {
                    continue;
                }
                let t = (rel.dot(segment) * inv).clamp(0., 1.);
                if t < contact && (rel - segment * t).length_squared() < 1.44 {
                    contact = t
                }
            }
            let mut impact = false;
            for i in 1..=steps {
                let next = local + delta;
                if !point_in(next, xy(w.size)) {
                    return false;
                }
                if w.at(cell(next)) != AIR || w.rigid.occupied(next) {
                    impact = true;
                    break;
                }
                local = next;
                if i as f32 >= contact * steps as f32 {
                    impact = true;
                    break;
                }
                if let Some(m) = mobs.iter_mut().find(|m| m.hp > 0 && m.contains(local)) {
                    if b.spec.damage > 0 {
                        m.hurt(b.spec.damage as i32, b.vel * 0.2)
                    }
                    impact = true;
                    break;
                }
            }
            b.pos = local + self.origin;
            if !impact && b.remaining > 0 {
                return true;
            }
            if b.spec.radius > 0 {
                w.cut(local, b.spec.radius as f32, world::Tool::Blast)
            }
            // A normal spray only tests its destination. Sweep the short
            // radial paths too, so a payload cannot leak through thin cover.
            let pose = Pose {
                pos: local,
                ..Default::default()
            };
            for i in 0..b.spec.count {
                let d = V::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 0.65;
                if (1..=10).any(|j| {
                    let p = local + d * (j as f32 / 10.);
                    w.at(cell(p)) != AIR || w.rigid.occupied(p)
                }) {
                    continue;
                }
                script::spray(w, pose, b.material, 1, d, b.vel * 0.08 + d * 3.);
            }
            false
        });
    }
}
