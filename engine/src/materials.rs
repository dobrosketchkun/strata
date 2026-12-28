//! Compile particle definitions into compact indices and contact masks.
use crate::fluid::{Kind, EXTRA, KINDS};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

pub const DEFAULT_JSON: &str = include_str!("../materials.json");
static ACTIVE: OnceLock<Arc<Registry>> = OnceLock::new();

pub fn registry() -> &'static Registry {
    shared()
}
pub(crate) fn shared() -> &'static Arc<Registry> {
    ACTIVE.get_or_init(|| Arc::new(Registry::parse(DEFAULT_JSON).expect("valid bundled materials")))
}

/// Install once, before using particles, reading blueprints or starting workers.
pub fn install(json: &str) -> Result<(), String> {
    let pack = Registry::parse(json)?;
    ACTIVE
        .set(Arc::new(pack))
        .map_err(|_| "Materials already initialized".into())
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Liquid,
    Grain,
    Gas,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u8,
    materials: Vec<Definition>,
    reactions: Vec<Contact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    id: String,
    name: String,
    color: String,
    phase: Phase,
    mass: f32,
    drag: f32,
    #[serde(default)]
    hint: String,
    #[serde(default)]
    glow: Option<String>,
    #[serde(default)]
    gravity: Option<f32>,
    #[serde(default)]
    rise: Option<f32>,
    #[serde(default)]
    viscosity: f32,
    #[serde(default)]
    cohesion: f32,
    #[serde(default)]
    wet: bool,
    #[serde(default)]
    fuel: bool,
    #[serde(default)]
    heat: f32,
    #[serde(default)]
    lifetime: Option<[f32; 2]>,
    #[serde(default)]
    decay: Option<String>,
    #[serde(default)]
    heated: Option<Change>,
    #[serde(default)]
    quenched: Option<Change>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    after: f32,
    into: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contact {
    from: String,
    near: String,
    into: String,
    #[serde(default)]
    tag: Option<u8>,
    #[serde(default)]
    every: Option<usize>,
}

pub struct Material {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub color: u32,
    pub glow: u32,
    pub hint: String,
    pub recipes: Vec<String>,
    pub phase: Phase,
    wire: String,
}

#[derive(Clone, Copy)]
pub struct Properties {
    pub phase: Phase,
    pub mass: f32,
    pub drag: f32,
    pub gravity: f32,
    pub rise: f32,
    pub viscosity: f32,
    pub cohesion: f32,
    pub heat: f32,
    pub wet: bool,
    pub fuel: bool,
    pub lifetime: Option<[f32; 2]>,
    pub decay: Option<Kind>,
    pub change: Option<(f32, Kind)>,
}

pub(crate) struct Rule {
    pub near: u64,
    pub into: Kind,
    pub tag: Option<u8>,
    pub every: usize,
}

pub struct Registry {
    records: Vec<Material>,
    ids: HashMap<String, Kind>,
    pub(crate) physics: Vec<Properties>,
    pub(crate) rules: Vec<Vec<Rule>>,
    pub(crate) triggers: Vec<u64>,
    pub(crate) hot: u64,
}

fn rgb(s: &str) -> Result<u32, String> {
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("Expected six hex digits, got {s:?}"));
    }
    Ok(u32::from_str_radix(s, 16).unwrap())
}

impl Registry {
    pub fn get(&self, id: &str) -> Option<Kind> {
        self.ids.get(id).copied()
    }
    pub fn materials(&self) -> &[Material] {
        &self.records
    }
    pub fn extras(&self) -> &[Material] {
        &self.records[KINDS.len()..]
    }
    pub fn properties(&self, kind: Kind) -> &Properties {
        &self.physics[kind as usize]
    }

    pub fn parse(json: &str) -> Result<Self, String> {
        let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if file.version != 1
            || file.materials.len() > KINDS.len() + EXTRA.len()
            || file.reactions.len() > 512
        {
            return Err(
                "Expected version 1, at most 36 additional materials and 512 reactions".into(),
            );
        }
        let mut ids = HashMap::new();
        let mut extra = EXTRA.into_iter();
        let builtin: HashMap<_, _> = KINDS.into_iter().map(|k| (format!("{k:?}"), k)).collect();
        let mut sorted = Vec::new();
        for d in file.materials {
            if d.id.is_empty()
                || d.id.len() > 40
                || !d.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || d.name.trim().is_empty()
                || d.name.chars().count() > 14
                || d.hint.chars().count() > 96
                || d.name.chars().chain(d.hint.chars()).any(char::is_control)
            {
                return Err(format!("Invalid id, name or hint for {:?}", d.id));
            }
            let kind = if let Some(&kind) = builtin.get(&d.id) {
                use Kind::*;
                let required = match kind {
                    Fire | Smoke | Steam | Gas => Phase::Gas,
                    Sand | Snow | Ore | Gold | Spore | Frost | Float | Spark | Meat | Salt
                    | Ash | Glow => Phase::Grain,
                    _ => Phase::Liquid,
                };
                if d.phase != required {
                    return Err(format!("Cannot change built-in phase of {}", d.id));
                }
                kind
            } else {
                extra.next().ok_or("Too many pack materials")?
            };
            if ids.insert(d.id.clone(), kind).is_some() {
                return Err(format!("Duplicate material {}", d.id));
            }
            sorted.push((kind, d));
        }
        for id in builtin.keys() {
            if !ids.contains_key(id) {
                return Err(format!("Missing built-in material {id}"));
            }
        }
        sorted.sort_unstable_by_key(|(kind, _)| *kind as u8);
        let resolve = |name: &str| {
            ids.get(name)
                .copied()
                .ok_or_else(|| format!("Unknown material {name}"))
        };
        let mut physics = Vec::new();
        let mut records = Vec::new();
        let mut hot = 0;
        for (kind, d) in sorted {
            if !(0.1..=20.).contains(&d.mass)
                || !(0.0..=40.).contains(&d.drag)
                || !(0.0..=80.).contains(&d.viscosity)
                || !(0.0..=200.).contains(&d.cohesion)
                || !(0.0..=8.).contains(&d.heat)
                || d.gravity.is_some_and(|v| !(-3.0..=3.).contains(&v))
                || d.rise.is_some_and(|v| !(-160.0..=160.).contains(&v))
                || (d.phase == Phase::Gas) != d.rise.is_some()
                || (d.phase == Phase::Gas && (d.gravity.is_some() || d.viscosity != 0.))
                || (d.phase != Phase::Grain && d.cohesion != 0.)
                || (d.phase == Phase::Grain && d.lifetime.is_some())
                || d.lifetime
                    .is_some_and(|[a, b]| !(0.05..=1000.).contains(&a) || !(a..=1000.).contains(&b))
                || (d.decay.is_some() && d.lifetime.is_none())
                || (d.heat > 0. && d.heated.is_some())
                || (d.heat == 0. && d.quenched.is_some())
                || (matches!(kind, Kind::Fire | Kind::Burning | Kind::Smoke | Kind::Steam)
                    && d.lifetime.is_none())
            {
                return Err(format!("Invalid physical properties for {}", d.id));
            }
            let change = if let Some(c) = d.heated.or(d.quenched) {
                if !(0.01..=600.).contains(&c.after) || c.into == d.id {
                    return Err(format!("Invalid thermal transition for {}", d.id));
                }
                Some((c.after, resolve(&c.into)?))
            } else {
                None
            };
            if d.heat > 0. {
                hot |= kind.bit();
            }
            physics.push(Properties {
                phase: d.phase,
                mass: d.mass,
                drag: d.drag,
                gravity: d.gravity.unwrap_or(1.),
                rise: d.rise.unwrap_or(0.),
                viscosity: d.viscosity,
                cohesion: d.cohesion,
                heat: d.heat,
                wet: d.wet,
                fuel: d.fuel,
                lifetime: d.lifetime,
                decay: d.decay.as_deref().map(resolve).transpose()?,
                change,
            });
            let wire = if (kind as usize) < KINDS.len() {
                d.id.clone()
            } else {
                format!("{}:{:?}", d.id, d.phase)
            };
            records.push(Material {
                kind,
                id: d.id,
                name: d.name,
                color: rgb(&d.color)?,
                glow: d.glow.as_deref().map(rgb).transpose()?.unwrap_or(0),
                hint: d.hint,
                recipes: Vec::new(),
                phase: d.phase,
                wire,
            });
        }
        let mut triggers = vec![0; records.len()];
        for i in 0..records.len() {
            let p = &physics[i];
            if let Some((after, to)) = p.change {
                let action = if p.heat > 0. { "Quench" } else { "Heat" };
                let line = format!(
                    "{action} to make {}. Threshold {after}.",
                    records[to as usize].name
                );
                records[i].recipes.push(line);
                let line = format!(
                    "Made by {} {}.",
                    if p.heat > 0. { "quenching" } else { "heating" },
                    records[i].name
                );
                records[to as usize].recipes.push(line);
            }
            if let Some([lo, hi]) = p.lifetime {
                let action = p.decay.map_or_else(
                    || "Disappears".to_string(),
                    |k| format!("Turns into {}", records[k as usize].name),
                );
                records[i]
                    .recipes
                    .push(format!("{action} after {lo} to {hi} seconds."));
                if let Some(to) = p.decay {
                    let line = format!("Forms when {} expires.", records[i].name);
                    records[to as usize].recipes.push(line);
                }
            }
        }
        let mut rules: Vec<Vec<Rule>> = (0..records.len()).map(|_| Vec::new()).collect();
        for c in file.reactions {
            let from = resolve(&c.from)?;
            let into = resolve(&c.into)?;
            let near = if c.near == "$hot" {
                hot
            } else {
                resolve(&c.near)?.bit()
            };
            let every = c.every.unwrap_or(1);
            if from == into || !(1..=10000).contains(&every) || c.tag.is_some_and(|t| t > 7) {
                return Err(format!("Invalid reaction for {}", c.from));
            }
            triggers[from as usize] |= near;
            let contact = if c.near == "$hot" {
                "a hot material"
            } else {
                &records[resolve(&c.near)? as usize].name
            };
            let line = format!(
                "Contact with {contact} produces {}.",
                records[into as usize].name
            );
            let source = format!(
                "Mix {} with {contact} to make this material.",
                records[from as usize].name
            );
            records[from as usize].recipes.push(line);
            records[into as usize].recipes.push(source);
            rules[from as usize].push(Rule {
                near,
                into,
                tag: c.tag,
                every,
            });
        }
        // Ignition arms the sparkpowder chain reaction in World.
        triggers[Kind::Spark as usize] |= hot;
        Ok(Self {
            records,
            ids,
            physics,
            rules,
            triggers,
            hot,
        })
    }
}

impl Kind {
    pub fn material(self) -> &'static Material {
        &registry().records[self as usize]
    }
    pub fn grain(self) -> bool {
        registry().properties(self).phase == Phase::Grain
    }
    pub fn hot(self) -> bool {
        registry().properties(self).heat > 0.
    }
    pub(crate) fn bit(self) -> u64 {
        1u64 << self as u8
    }
}

// Keep classic Workshop names intact. New names include the phase so that a
// timed gas cannot silently become a grain whose life field represents radius.
impl From<Kind> for &'static str {
    fn from(k: Kind) -> Self {
        &k.material().wire
    }
}
impl TryFrom<String> for Kind {
    type Error = String;
    fn try_from(key: String) -> Result<Self, String> {
        registry()
            .get(key.split(':').next().unwrap())
            .filter(|kind| kind.material().wire == key)
            .ok_or_else(|| format!("Missing material or phase mismatch: {key}"))
    }
}
