//! Authored gameplay data. Skin determines sprite, collider and tissue family.
//! Creature IDs survive file reordering. Prefabs are baked into independent blueprints.
use crate::engine::script::Program;
use crate::{
    engine::{materials, prefab},
    fluid::Kind,
    monsters::Species,
    regions::Region,
};
use serde::{Deserialize, Deserializer};
use std::sync::{RwLock, RwLockReadGuard};
use std::{collections::HashMap, fs, path::Path, sync::OnceLock};

pub(crate) const CREATURES: &str = include_str!("../assets/creatures.json");
pub(crate) const PLANS: &str = include_str!("../assets/prefabs.json");
pub(crate) const SCRIPTS: &str = include_str!("../assets/behaviors.rhai");
static ACTIVE: OnceLock<Catalog> = OnceLock::new();

fn material<'de, D: Deserializer<'de>>(input: D) -> Result<Kind, D::Error> {
    let id = String::deserialize(input)?;
    materials::registry()
        .get(&id)
        .ok_or_else(|| serde::de::Error::custom(format!("Unknown material {id}")))
}
fn residue<'de, D: Deserializer<'de>>(input: D) -> Result<Option<Kind>, D::Error> {
    material(input).map(Some)
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Attack {
    Dash {
        speed: f32,
        ticks: u16,
        #[serde(default)]
        lift: f32,
        aimed: bool,
        #[serde(default)]
        smash: bool,
        #[serde(default)]
        die: bool,
    },
    Volley {
        #[serde(deserialize_with = "material")]
        material: Kind,
        speed: f32,
        lifetime: u16,
        count: u8,
        #[serde(default)]
        gravity: f32,
        #[serde(default)]
        spread: f32,
        #[serde(default)]
        recoil: f32,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Creature {
    pub id: String,
    pub name: String,
    pub skin: Species,
    pub flies: bool,
    pub speed: f32,
    pub health: i32,
    pub sight: f32,
    pub range: f32,
    pub windup: u16,
    pub cooldown: u16,
    pub damage: i32,
    pub hit_heat: i32,
    #[serde(default, deserialize_with = "residue")]
    pub residue: Option<Kind>,
    #[serde(default)]
    pub burst: u8,
    pub attack: Attack,
    pub brain: Option<String>,
    #[serde(default, deserialize_with = "tint")]
    pub tint: Option<u32>,
    #[serde(skip)]
    pub index: u8,
}

fn tint<'de, D: Deserializer<'de>>(input: D) -> Result<Option<u32>, D::Error> {
    let s = String::deserialize(input)?;
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(serde::de::Error::custom("Expected six hex digits"));
    }
    Ok(Some(u32::from_str_radix(&s, 16).unwrap()))
}
impl Creature {
    pub fn ranged(&self) -> bool {
        matches!(self.attack, Attack::Volley { .. })
    }
    fn valid(&self) -> bool {
        let attack = match self.attack {
            Attack::Dash {
                speed, ticks, lift, ..
            } => {
                (1.0..=120.).contains(&speed)
                    && (1..=300).contains(&ticks)
                    && (0.0..=90.).contains(&lift)
            }
            Attack::Volley {
                speed,
                lifetime,
                count,
                gravity,
                spread,
                recoil,
                ..
            } => {
                (1.0..=200.).contains(&speed)
                    && (1..=600).contains(&lifetime)
                    && (1..=9).contains(&count)
                    && (0.0..=200.).contains(&gravity)
                    && (0.0..=1.).contains(&spread)
                    && (0.0..=90.).contains(&recoil)
            }
        };
        attack
            && (1..=40).contains(&self.id.len())
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !self.name.trim().is_empty()
            && self.name.chars().count() <= 22
            && !self.name.chars().any(char::is_control)
            && (1..=1000).contains(&self.health)
            && (0..=100).contains(&self.damage)
            && (0..=100).contains(&self.hit_heat)
            && (1..=300).contains(&self.windup)
            && (10..=3600).contains(&self.cooldown)
            && (1.0..=95.).contains(&self.speed)
            && (1.0..=180.).contains(&self.sight)
            && (1.0..=180.).contains(&self.range)
            && self.burst <= 100
            && (self.burst == 0 || self.residue.is_some())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u8,
    creatures: Vec<Creature>,
    regions: HashMap<String, Vec<String>>,
}
pub struct Catalog {
    pub rules: crate::powers::Rules,
    scripts: RwLock<Program>,
    pub creatures: Vec<Creature>,
    pub prefabs: Vec<prefab::Prefab>,
    ids: HashMap<String, usize>,
    base: [usize; 8],
    pools: [Vec<usize>; 5],
}

impl Catalog {
    pub fn scripts(&self) -> RwLockReadGuard<'_, Program> {
        self.scripts.read().expect("script library")
    }

    fn compile_scripts<'a>(
        source: &str,
        required: impl Iterator<Item = &'a str>,
    ) -> Result<Program, String> {
        let scripts = Program::compile(source.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("behaviors.rhai: {e}"))?;
        for name in required {
            if !scripts.contains(name) {
                return Err(format!("Missing function {name} in behaviors.rhai"));
            }
        }
        Ok(scripts)
    }

    pub fn reload<'a>(
        &'a self,
        source: &str,
        live: impl Iterator<Item = &'a str>,
    ) -> Result<(), String> {
        let needed = self
            .prefabs
            .iter()
            .flat_map(|p| p.blueprint.scripts())
            .chain(live);
        let next = Self::compile_scripts(source, needed)?;
        next.check()?;
        *self.scripts.write().expect("script library") = next;
        Ok(())
    }
    pub fn parse(actors: &str, plans: &str) -> Result<Self, String> {
        Self::with_scripts(actors, plans, SCRIPTS)
    }
    pub fn with_scripts(actors: &str, plans: &str, source: &str) -> Result<Self, String> {
        Self::with_pack(
            actors,
            plans,
            source,
            crate::powers::BOOK,
            crate::powers::SOURCE,
        )
    }
    pub(crate) fn with_pack(
        actors: &str,
        plans: &str,
        source: &str,
        book: &str,
        game: &str,
    ) -> Result<Self, String> {
        let File {
            version,
            mut creatures,
            mut regions,
        } = serde_json::from_str(actors).map_err(|e| format!("creatures.json: {e}"))?;
        if version != 1 || creatures.len() > 64 {
            return Err("Expected version 1 and up to 64 creatures".into());
        }
        let mut ids = HashMap::new();
        for (i, c) in creatures.iter_mut().enumerate() {
            if !c.valid() || ids.insert(c.id.clone(), i).is_some() {
                return Err(format!("Invalid or duplicate creature {}", c.id));
            }
            c.index = i as u8;
        }
        let mut base = [0; 8];
        for skin in Species::ALL {
            let key = format!("{skin:?}");
            let index = *ids
                .get(&key)
                .ok_or_else(|| format!("Missing creature {key}"))?;
            if creatures[index].skin != skin {
                return Err(format!("Keep original skin for {key}"));
            }
            base[skin as usize] = index;
        }
        let mut pools = [const { Vec::new() }; 5];
        for region in crate::regions::REGIONS {
            let key = format!("{region:?}");
            let pool = regions
                .remove(&key)
                .ok_or_else(|| format!("Missing region {key}"))?;
            if pool.len() > 10 {
                return Err(format!("Too many entries in {key}"));
            }
            for id in pool {
                pools[region as usize].push(
                    *ids.get(&id)
                        .ok_or_else(|| format!("Unknown creature {id} in {key}"))?,
                );
            }
        }
        if !regions.is_empty() {
            return Err("Unknown region".into());
        }
        let prefabs = prefab::compile(plans).map_err(|e| format!("prefabs.json: {e}"))?;
        let scripts =
            Self::compile_scripts(source, prefabs.iter().flat_map(|p| p.blueprint.scripts()))?;
        let rules = crate::powers::Rules::load(book, game, &creatures)?;
        Ok(Self {
            rules,
            scripts: RwLock::new(scripts),
            creatures,
            prefabs,
            ids,
            base,
            pools,
        })
    }
    pub fn get(&self, id: &str) -> Option<&Creature> {
        self.ids.get(id).map(|&i| &self.creatures[i])
    }
    pub fn original(&self, skin: Species) -> &Creature {
        &self.creatures[self.base[skin as usize]]
    }
    pub fn pick(&self, region: Region, roll: usize) -> Option<&Creature> {
        self.pools[region as usize]
            .get(roll)
            .map(|&i| &self.creatures[i])
    }
}
pub fn catalog() -> &'static Catalog {
    ACTIVE.get_or_init(|| Catalog::parse(CREATURES, PLANS).expect("valid bundled entities"))
}
pub fn load(root: &Path) -> Result<(), String> {
    let read = |name: &str, default: &str| match fs::read_to_string(root.join(name)) {
        Ok(data) => Ok(data),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(default.to_owned()),
        Err(e) => Err(format!("{name}: {e}")),
    };
    let actors = read("creatures.json", CREATURES)?;
    let plans = read("prefabs.json", PLANS)?;
    let source = read("behaviors.rhai", SCRIPTS)?;
    let book = read("expedition.json", crate::powers::BOOK)?;
    let game = read("expedition.rhai", crate::powers::SOURCE)?;
    let pack = Catalog::with_pack(
        actors.trim_start_matches('\u{feff}'),
        plans.trim_start_matches('\u{feff}'),
        source.trim_start_matches('\u{feff}'),
        book.trim_start_matches('\u{feff}'),
        game.trim_start_matches('\u{feff}'),
    )?;
    ACTIVE
        .set(pack)
        .map_err(|_| "Entities already initialized".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        checks,
        engine::{blueprint::Blueprint, props::Prop},
        scenes, v,
        world::World,
        ROCK, V,
    };
    use serde_json::{json, Value};

    #[test]
    fn invalid_entities_fail_before_placement() {
        for (path, value) in [
            ("/regions/Bloom/0", json!("Missing")),
            ("/creatures/0/attack/ticks", json!(0)),
            ("/creatures/1/id", json!("Tick")),
            ("/creatures/8/attack/material", json!("Missing")),
            ("/creatures/8/attack/count", json!(100)),
        ] {
            let mut file: Value = serde_json::from_str(CREATURES).unwrap();
            *file.pointer_mut(path).unwrap() = value;
            assert!(Catalog::parse(&file.to_string(), PLANS).is_err(), "{path}");
        }
        for (path, value) in [
            ("/parts/ice_bomb/impact", json!(0)),
            ("/parts/hammer/shape", json!(["##.##"])),
            ("/parts/gate/axle", json!([0, 20])),
            ("/prefabs/0/parts/1/release", json!("slug")),
            ("/prefabs/0/parts/0/at", json!([41, 35])),
            ("/prefabs/4/parts/0/at", json!([8, 43])),
        ] {
            let mut file: Value = serde_json::from_str(PLANS).unwrap();
            *file.pointer_mut(path).unwrap() = value;
            assert!(prefab::compile(&file.to_string()).is_err(), "{path}");
        }
    }

    fn sample(name: &str) -> Blueprint {
        let bp = &catalog()
            .prefabs
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .blueprint;
        Blueprint::decode(&bp.encode().unwrap()).unwrap()
    }

    #[test]
    fn rotated_hoists_keep_independent_anchors_and_links() {
        let mut bp = sample("Chain hoist");
        bp.rotate();
        let bp = Blueprint::decode(&bp.encode().unwrap()).unwrap();
        let mut w = World::new((130, 60), 37);
        bp.place(&mut w, (3, 3), None).unwrap();
        let h = *w.rigid.parts.keys().next().unwrap();
        bp.place(&mut w, (65, 3), None).unwrap();
        let other = *w.rigid.parts.keys().find(|&&k| k != h).unwrap();
        let chain = |w: &World, k| w.rigid.parts[&k].prop.and_then(Prop::chain);
        let a = chain(&w, h).unwrap().anchor;
        assert_eq!(w.at(crate::cell(a)), ROCK);
        assert_eq!(chain(&w, other).unwrap().anchor - a, v(62., 0.));
        let contact = w.pose(w.rigid.parts[&h].id()).unwrap().pos;
        w.rigid.kick(h, V::X, contact);
        assert_eq!(chain(&w, h).unwrap().links, 1);
        w.rigid.kick(h, V::X, contact);
        assert!(chain(&w, h).is_none());
        assert_eq!(chain(&w, other).unwrap().links, 2);
    }

    #[test]
    fn kick_arms_capsule_and_impact_releases_payload() {
        // A hard landing can fracture the unarmed shell without triggering a charge.
        for (kick, y, intact) in [(false, 40, true), (false, 10, false), (true, 40, false)] {
            let mut w = World::new((100, 90), 37);
            w.rect(0, 75, 100, 15, ROCK);
            sample("Frost capsule")
                .place(&mut w, (43, y), None)
                .unwrap();
            let h = *w.rigid.parts.keys().next().unwrap();
            let id = w.rigid.parts[&h].id();
            if kick {
                w.rigid.kick(h, V::Y, w.pose(id).unwrap().pos);
            }
            assert_eq!(w.rigid.parts[&h].prop.unwrap().armed(), kick);
            let mut blasts = 0;
            for _ in 0..90 {
                checks::run(&mut w, 1);
                blasts += w
                    .events()
                    .iter()
                    .filter(|e| matches!(e, crate::engine::Event::Blast { .. }))
                    .count();
            }
            assert_eq!(blasts, usize::from(kick));
            assert_eq!(w.p.iter().any(|p| p.kind == Kind::Frost), kick);
            assert_eq!(w.pose(id).is_some(), intact);
        }
    }

    #[test]
    fn scripted_machines_respond_to_water_and_impact() {
        let mut w = scenes::scene(23);
        let gate = w.rigid.parts.values().find_map(|b| b.target).unwrap();
        checks::run(&mut w, 65);
        assert!(w.rigid.parts[&w.rigid.handle(gate).unwrap()]
            .pivot
            .is_some());
        assert!(w.p.iter().any(|p| p.kind == Kind::Fire));
        assert!(w.p.iter().any(|p| p.kind == Kind::Glow));
        assert!(w.p.iter().any(|p| p.kind == Kind::Float));
        assert!(!w.p.iter().any(|p| p.kind == Kind::Water && p.p.y > 110.));
        checks::run(&mut w, 160);
        assert!(crate::gameplay::fault(&w).is_none());
        assert!(w
            .rigid
            .parts
            .values()
            .filter_map(|b| b.script.as_ref())
            .any(|s| s.name == "flood_gate" && s.state == 2));
        assert!(w.p.iter().any(|p| p.kind == Kind::Gel));
    }
    #[test]
    fn missing_prefab_handlers_are_rejected() {
        assert!(Catalog::with_scripts(CREATURES, PLANS, "fn unrelated() {}").is_err());
        assert!(Catalog::with_scripts(CREATURES, PLANS, "fn broken(").is_err());
        catalog().scripts().check().unwrap();
    }
    #[test]
    fn reload_is_atomic_and_preserves_live_state() {
        let pack = Catalog::parse(CREATURES, PLANS).unwrap();
        let mut w = World::new((80, 80), 37);
        let h = Prop::Crate.spawn(&mut w, v(40., 40.));
        let instance = crate::engine::script::Instance::new("counter").unwrap();
        w.rigid.parts.get_mut(&h).unwrap().script = Some(instance);
        let change = |body: &str| {
            pack.reload(
                &format!("{SCRIPTS}\nfn counter(){{{body}}}"),
                ["counter"].into_iter(),
            )
        };
        change("this.state += 2;").unwrap();
        pack.scripts().step(&mut w, None);
        assert!(change("this.remove(); this.blast(200);").is_err());
        assert!(pack.reload(SCRIPTS, ["counter"].into_iter()).is_err());
        pack.scripts().step(&mut w, None);
        change("this.state *= 3;").unwrap();
        pack.scripts().step(&mut w, None);
        let s = w.rigid.parts[&h].script.as_ref().unwrap();
        assert_eq!((s.age, s.state), (3, 12));
    }
    #[test]
    fn payload_range_releases_gate_and_mixes_spores() {
        let mut w = scenes::scene(22);
        let gate = w.rigid.parts.values().find_map(|b| b.target).unwrap();
        let start = w.pose(gate).unwrap().pos.y;
        checks::run(&mut w, 120);
        assert!(w.pose(gate).unwrap().pos.y > start + 12.);
        assert!(w.p.iter().any(|p| p.kind == Kind::Gel));
        assert!(w.p.iter().any(|p| p.kind == Kind::Glow));
    }
}
