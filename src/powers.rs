//! Expedition's script bindings and per-world state. The engine owns evaluation
//! budgets. The host resolves effects against the current streaming window.
use crate::{
    engine::script::{self, Director, Effect, Instance, Role, Signals},
    entities::{catalog, Creature},
    mine::Mine,
    solids::Pose,
    *,
};
use serde::{Deserialize, Serialize};
mod recipe;

pub(crate) const BOOK: &str = include_str!("../assets/expedition.json");
pub(crate) const SOURCE: &str = include_str!("../assets/expedition.rhai");
const BOOST_TICKS: u8 = 12;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    #[serde(default)]
    visual: Option<recipe::Recipe>,
    pub script: String,
    pub name: String,
    pub hint: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u8,
    abilities: Vec<Entry>,
    events: Vec<Entry>,
}

pub struct Rules {
    pub director: Director,
    pub abilities: Vec<Entry>,
    pub events: Vec<Entry>,
}

impl Rules {
    pub fn load(json: &str, source: &str, creatures: &[Creature]) -> Result<Self, String> {
        let File {
            version,
            abilities,
            events,
        } = serde_json::from_str(json).map_err(|e| format!("expedition.json: {e}"))?;
        if version != 1 || abilities.len() > 24 || events.len() > 24 {
            return Err("expedition.json needs version 1 and at most 24 entries per list".into());
        }
        let director = Director::compile(source).map_err(|e| format!("expedition.rhai: {e}"))?;
        let check = |name: &str, role| {
            director
                .check(name, role)
                .map_err(|e| format!("expedition.rhai: {e}"))
        };
        for (list, role) in [(&abilities, Role::Ability), (&events, Role::Event)] {
            let mut seen = std::collections::HashSet::new();
            for entry in list {
                let text_ok = |s: &str, max| {
                    !s.trim().is_empty()
                        && !s.chars().any(char::is_control)
                        && s.chars().count() <= max
                };
                if !text_ok(&entry.name, 22)
                    || !text_ok(&entry.hint, 90)
                    || !seen.insert(&entry.script)
                {
                    return Err(format!(
                        "Invalid or duplicate entry {} in expedition.json",
                        entry.script
                    ));
                }
                if let Some(visual) = &entry.visual {
                    Instance::new(&entry.script)?;
                    if visual.is_cast() != (role == Role::Ability) {
                        return Err(format!("Invalid trigger for {}", entry.script));
                    }
                } else {
                    check(&entry.script, role)?;
                }
            }
        }
        for c in creatures {
            if let Some(name) = &c.brain {
                check(name, Role::Creature)?;
            }
        }
        Ok(Self {
            director,
            abilities,
            events,
        })
    }
    fn run(&self, role: Role, s: &mut Instance, signals: Signals) -> Vec<Effect> {
        let entries = if role == Role::Ability {
            &self.abilities
        } else {
            &self.events
        };
        if let Some(recipe) = entries
            .iter()
            .find(|e| e.script == s.name)
            .and_then(|e| e.visual.as_ref())
        {
            recipe.run(s, &signals)
        } else {
            self.director.run(role, s, signals)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fluid::Kind, mine::Input, monsters::Monster, world::World};

    fn arena() -> Mine {
        let mut g = Mine::new(37);
        g.world = World::with_options(mine::SIZE, 37, mine::TERRAIN_OPTIONS);
        g.wildlife = Default::default();
        g.hover = true;
        g
    }
    #[test]
    fn frost_jet_stops_at_thin_walls_and_tool_switches_keep_cooldown() {
        let mut g = arena();
        let center = g.pos - g.origin - v(0., 5.);
        let (x, y) = cell(center);
        g.powers.equip("frost_jet").unwrap();
        let target = Some(g.pos + v(48., -5.));
        g.world.rect(x + 5, y - 8, 1, 16, WALL);
        g.cast(target);
        assert!(g.world.p.iter().all(|p| p.p.x < (x + 5) as f32));
        g.world.rect(x + 5, y - 8, 1, 16, AIR);
        g.world.p.clear();
        g.powers.clear();
        g.cast(None);
        g.powers.equip("frost_jet").unwrap();
        for _ in 0..3 {
            g.cast(target);
        }
        assert!(g.world.p.is_empty());
        g.cast(target);
        assert_eq!(g.world.p.len(), 14);
        assert!(g
            .world
            .p
            .iter()
            .all(|p| p.kind == Kind::Frost && p.vel.x > 90.));
        g.world.fill(x + 15, y - 7, 10, 14, Kind::Water);
        for _ in 0..14 {
            g.advance(Input::default());
        }
        assert!(g.world.p.iter().any(|p| p.kind == Kind::Snow));
    }
    #[test]
    fn drill_hits_cover_and_fires_a_single_dust_trigger() {
        let mut g = arena();
        let (x, y) = cell(g.pos - g.origin);
        g.world.rect(x + 28, y - 24, 6, 40, WALL);
        g.world.rebuild();
        g.powers.toggle("cave_dust").unwrap();
        g.powers.equip("ember_drill").unwrap();
        g.advance(Input {
            aim: Some(g.pos + v(60., -5.)),
            ..Default::default()
        });
        assert_eq!(g.world.blasts.len(), 1);
        let (point, r, _) = g.world.blasts[0];
        assert!((point.x - (x + 28) as f32).abs() < 1. && r == 7.);
        assert!(g.world.p.iter().any(|q| q.kind == Kind::Sand));
        assert_eq!(g.powers.events[0].timer, 24);
        g.advance(Input::default());
        assert_eq!(g.powers.events[0].timer, 23);
        assert!(g.script_fault().is_none());
    }
    #[test]
    fn simultaneous_events_observe_the_same_tick_and_disable_cleanly() {
        let mut g = arena();
        g.health = 62;
        g.powers.toggle("harvest").unwrap();
        g.powers.toggle("snowfall").unwrap();
        let mut victim = Monster::new(monsters::Species::Tick, g.pos - g.origin + V::X * 45.);
        victim.hp = 0;
        g.wildlife.mobs.push(victim);
        g.advance(Input::default());
        assert_eq!(g.health, 74);
        assert_eq!(g.powers.events[0].state, 1);
        assert!(g.world.p.iter().any(|p| p.kind == Kind::Snow));
        g.powers.toggle("snowfall").unwrap();
        g.world.p.clear();
        for _ in 0..10 {
            g.advance(Input::default());
        }
        assert_eq!(g.health, 74);
        assert!(!g.world.p.iter().any(|p| p.kind == Kind::Snow));
    }
    #[test]
    fn vault_moves_the_miner_and_does_not_fire_blast() {
        let mut g = arena();
        g.grace = 0;
        let p = g.pos;
        g.powers.equip("vault").unwrap();
        for _ in 0..12 {
            g.advance(Input {
                aim: Some(p + v(40., -20.)),
                ..Default::default()
            });
        }
        assert!(g.pos.x > p.x + 12. && g.pos.y < p.y - 12.);
        assert_eq!(g.powers.equipped().unwrap().age, 1);
        assert_eq!(g.grace, 21);
        assert!(g.world.blasts.is_empty());
    }
    #[test]
    fn vault_respects_a_one_cell_wall_and_returns_control() {
        let mut g = arena();
        g.hover = false;
        let p = g.pos;
        let (x, y) = cell(p - g.origin);
        g.world.rect(x - 10, y - 48, 1, 60, WALL);
        g.powers.equip("vault").unwrap();
        g.advance(Input {
            aim: Some(p - V::X * 40.),
            ..Default::default()
        });
        for _ in 0..BOOST_TICKS {
            g.advance(Input::default());
        }
        assert!(g.pos.y < p.y - 12. && g.pos.x < p.x - 5. && g.pos.x > p.x - 10.);
        assert_eq!(g.vel.x, 0.);
        g.advance(Input {
            axis: 1.,
            ..Default::default()
        });
        assert!(g.vel.x > 0.);
    }
    #[test]
    fn role_checks_and_runtime_faults_are_atomic() {
        assert!(Rules::load(
            BOOK,
            &SOURCE.replace("this.strike(7);", "this.attack();"),
            &[]
        )
        .is_err());
        assert!(Rules::load(&BOOK.replace("harvest", "gone"), SOURCE, &[]).is_err());
        let d = Director::compile("fn bad(){this.state=9; this.heal(3); this.attack();}").unwrap();
        let mut s = Instance::new("bad").unwrap();
        assert!(d.run(Role::Event, &mut s, Signals::default()).is_empty());
        assert!(s.fault.is_some());
        assert_eq!((s.age, s.state), (0, 0));
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Powers {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) bolts: Vec<recipe::Bolt>,
    #[serde(default)]
    pub(crate) boost_ticks: u8,
    equipped: Option<String>,
    abilities: Vec<Instance>,
    events: Vec<Instance>,
    previous_region: Option<u8>,
}

impl Powers {
    pub fn equipped(&self) -> Option<&Instance> {
        self.abilities
            .iter()
            .find(|s| Some(&s.name) == self.equipped.as_ref())
    }
    pub fn selected(&self) -> Option<&'static Entry> {
        let id = self.equipped.as_ref()?;
        catalog().rules.abilities.iter().find(|e| e.script == *id)
    }
    pub fn clear(&mut self) {
        self.equipped = None;
    }
    pub fn equip(&mut self, name: &str) -> Result<(), String> {
        self.equip_with(name, &catalog().rules)
    }
    pub(crate) fn equip_with(&mut self, name: &str, rules: &Rules) -> Result<(), String> {
        if !rules.abilities.iter().any(|e| e.script == name) {
            return Err(format!("Unknown ability {name}"));
        }
        if !self.abilities.iter().any(|s| s.name == name) {
            self.abilities.push(Instance::new(name)?);
        }
        self.equipped = Some(name.to_owned());
        Ok(())
    }
    pub fn active(&self, name: &str) -> bool {
        self.events.iter().any(|s| s.name == name)
    }
    pub(crate) fn event(&self, name: &str) -> Option<&Instance> {
        self.events.iter().find(|s| s.name == name)
    }
    pub fn toggle(&mut self, name: &str) -> Result<(), String> {
        self.toggle_with(name, &catalog().rules)
    }
    pub(crate) fn toggle_with(&mut self, name: &str, rules: &Rules) -> Result<(), String> {
        if !rules.events.iter().any(|e| e.script == name) {
            return Err(format!("Unknown event {name}"));
        }
        if self.active(name) {
            self.events.retain(|s| s.name != name);
        } else {
            self.events.push(Instance::new(name)?);
        }
        Ok(())
    }
    pub(crate) fn valid(&self) -> bool {
        let valid = |entries: &[Instance]| {
            entries.len() <= 24
                && entries
                    .iter()
                    .enumerate()
                    .all(|(i, s)| s.valid() && !entries[..i].iter().any(|b| b.name == s.name))
        };
        self.bolts_valid()
            && self.boost_ticks <= BOOST_TICKS
            && valid(&self.abilities)
            && valid(&self.events)
            && (self.equipped.is_none() || self.equipped().is_some())
            && self
                .previous_region
                .is_none_or(|r| (r as usize) < worldgen::active().biomes.len())
    }
    pub(crate) fn missing(&self) -> Option<&str> {
        let rules = &catalog().rules;
        [
            (&self.abilities, &rules.abilities),
            (&self.events, &rules.events),
        ]
        .into_iter()
        .find_map(|(instances, entries)| {
            instances
                .iter()
                .find(|s| !entries.iter().any(|e| e.script == s.name))
                .map(|s| s.name.as_str())
        })
    }
    fn cooldowns(&mut self) {
        for s in &mut self.abilities {
            s.timer = (s.timer - 1).max(0);
        }
    }
}

impl Mine {
    pub fn script_fault(&self) -> Option<String> {
        let brains = self.wildlife.mobs.iter().filter_map(|m| m.brain.as_ref());
        self.powers
            .equipped()
            .into_iter()
            .chain(&self.powers.events)
            .chain(brains)
            .find_map(|s| {
                s.fault.as_ref().map(|e| {
                    format!(
                        "{} stopped / {}",
                        s.name,
                        e.chars().take(42).collect::<String>()
                    )
                })
            })
            .or_else(|| gameplay::fault(&self.world))
    }
    fn signals(&self) -> Signals {
        Signals {
            health: self.health,
            grounded: self.grounded,
            region: self.map.at(self.pos.y as i32).id.clone(),
            tick: self.world.tick,
            ..Signals::default()
        }
    }
    #[cfg(test)]
    fn cast(&mut self, target: Option<V>) {
        self.cast_with(target, &catalog().rules)
    }
    pub(crate) fn cast_with(&mut self, target: Option<V>, rules: &Rules) {
        self.powers.cooldowns();
        let (Some(t), Some(id)) = (target, &self.powers.equipped) else {
            return;
        };
        let delta = t - self.pos + v(0., 5.);
        if delta.length_squared() < 0.01 {
            return;
        }
        let signals = Signals {
            delta,
            ..self.signals()
        };
        let Some(s) = self
            .powers
            .abilities
            .iter_mut()
            .find(|s| &s.name == id && s.timer == 0)
        else {
            return;
        };
        let actions = rules.run(Role::Ability, s, signals);
        for action in actions {
            self.resolve(action, t);
        }
    }

    pub(crate) fn world_events(&mut self, before_kills: u32, before_health: i32, rules: &Rules) {
        let region = self.map.at(self.pos.y as i32).index;
        let prev = self.powers.previous_region.replace(region);
        if self.powers.events.is_empty() || self.health == 0 {
            return;
        }
        let signals = Signals {
            entered: prev != Some(region),
            kills: self.wildlife.kills.saturating_sub(before_kills),
            hurt: (before_health - self.health).max(0),
            blasts: self
                .world
                .events()
                .iter()
                .filter(|e| matches!(e, engine::Event::Blast { .. }))
                .count(),
            ..self.signals()
        };
        let mut pending = Vec::new();
        for s in &mut self.powers.events {
            pending.extend(rules.run(Role::Event, s, signals.clone()));
        }
        for action in pending {
            self.resolve(action, self.pos);
        }
    }

    fn resolve(&mut self, action: Effect, target: V) {
        let center = self.pos - v(0., 5.);
        let pos = center - self.origin;
        let pose = Pose {
            pos,
            ..Default::default()
        };
        match action {
            Effect::Projectile(kind, spec) => self.powers.launch(center, target, kind, spec),
            Effect::Strike(radius) => self.strike(target, radius),
            Effect::Jet(kind, n, speed) => {
                let dir = (target - center).normalize_or_zero();
                // Sweep each stream to its starting point so even a one-cell wall
                // intercepts particles at the edge of the nozzle.
                for i in 0..n {
                    let d = V::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 0.65;
                    let offset = dir * 7. + d;
                    if (1..=24).any(|j| {
                        let p = pos + offset * (j as f32 / 24.);
                        self.world.at(cell(p)) != AIR || self.world.rigid.occupied(p)
                    }) {
                        continue;
                    }
                    script::spray(&mut self.world, pose, kind, 1, offset, dir * speed + d * 2.);
                }
            }
            Effect::Emit(kind, n, d, vel) => script::spray(&mut self.world, pose, kind, n, d, vel),
            Effect::Boost(v) => {
                self.vel = v;
                self.powers.boost_ticks = BOOST_TICKS;
            }
            Effect::Heal(amount) => self.health = (self.health + amount).min(100),
            Effect::Guard(ticks) => self.grace = self.grace.max(ticks),
            Effect::Steer(_) | Effect::Attack => unreachable!("creature-only command"),
        }
    }
}
