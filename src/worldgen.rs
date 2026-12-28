//! Compile pack references once. Chunk generation only reads the resulting tables.
use crate::{entities, fluid::Kind, regions::Region, *};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, OnceLock},
};
pub(crate) mod editor;
#[cfg(test)]
mod tests;

pub const DEFAULT: &str = include_str!("../assets/world.json");
static MAP: OnceLock<Arc<Map>> = OnceLock::new();

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u8,
    default: String,
    ground: i32,
    deep_start: i32,
    layouts: BTreeMap<String, Vec<String>>,
    biomes: BTreeMap<String, Definition>,
    structures: BTreeMap<String, Vec<Rect>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    style: Region,
    name: String,
    guide: String,
    height: Option<i32>,
    scale: [f64; 2],
    opening: f64,
    pocket_threshold: f64,
    ore_width: f64,
    rock: Option<String>,
    rim: Option<String>,
    icon: Option<[u8; 7]>,
    deposits: Vec<String>,
    pockets: Option<Vec<String>>,
    structures: Vec<String>,
    props: Vec<PropType>,
    creatures: Option<Vec<String>>,
    encounters: Vec<(String, i32, i32)>,
    #[serde(default)]
    landmarks: Vec<(String, i32, i32)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rect {
    at: Cell,
    size: Cell,
    paint: String,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PropType {
    Crate,
    Keg,
    Weight,
}
#[derive(Clone, Copy)]
pub struct Brush {
    pub at: Cell,
    pub size: Cell,
    pub tile: u8,
    pub fill: Option<Kind>,
}
#[derive(Clone, Copy, Debug)]
pub enum Structure {
    Builtin(u8),
    Custom(usize),
}
pub struct Biome {
    pub id: String,
    pub index: u8,
    pub style: Region,
    pub name: String,
    pub guide: String,
    pub bottom: i32,
    pub site: V,
    pub scale: [f64; 2],
    pub opening: f64,
    pub pocket_threshold: f64,
    pub ore_width: f64,
    pub rock: Option<u32>,
    pub rim: Option<u32>,
    pub icon: Option<[u8; 7]>,
    pub deposits: Vec<Kind>,
    pub pockets: Vec<Kind>,
    pub structures: Vec<Structure>,
    pub props: Vec<PropType>,
    pub creatures: Option<Vec<usize>>,
    pub encounters: Vec<(usize, Cell)>,
    pub landmarks: Vec<(usize, Cell)>,
}

pub struct Map {
    pub layout: String,
    pub key: u32,
    pub ground: i32,
    pub deep_start: i32,
    pub biomes: Vec<Biome>,
    pub structures: Vec<Vec<Brush>>,
    period: i32,
}
const BUILTINS: [&str; 8] = [
    "pool", "terraces", "bridge", "hoist", "dam", "tower", "landing", "grotto",
];

fn material(id: &str) -> Result<Kind, String> {
    engine::materials::registry()
        .get(id)
        .ok_or_else(|| format!("Unknown particle {id}"))
}
fn color(value: Option<String>) -> Result<Option<u32>, String> {
    value
        .map(|s| {
            if s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
                Ok(u32::from_str_radix(&s, 16).unwrap())
            } else {
                Err(format!("Invalid RGB color {s}"))
            }
        })
        .transpose()
}
fn id(s: &str) -> bool {
    (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn label(s: &str, n: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= n && !s.chars().any(char::is_control)
}
fn compile_brush(r: Rect) -> Result<Brush, String> {
    let (x, y) = r.at;
    let (w, h) = r.size;
    if !(-72..=72).contains(&x)
        || !(-66..=66).contains(&y)
        || !(1..=145).contains(&w)
        || !(1..=133).contains(&h)
        || x + w > 73
        || y + h > 67
    {
        return Err(format!(
            "Rectangle {:?} {:?} exceeds the stamp bounds",
            r.at, r.size
        ));
    }
    let (tile, fill) = match r.paint.as_str() {
        "air" => (AIR, None),
        "wood" => (WOOD, None),
        "rock" => (ROCK, None),
        "ore" => (ORE, None),
        "lamp" => (LAMP, None),
        "wall" => (WALL, None),
        other => (AIR, Some(material(other)?)),
    };
    Ok(Brush {
        at: r.at,
        size: r.size,
        tile,
        fill,
    })
}
// Only data used to generate the selected world belongs in the save key.
// A translation, a palette edit or a new unrelated layout must leave the run accessible.
fn recipe(text: &str, layout: &str) -> Result<String, String> {
    let mut doc: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let root = doc.as_object_mut().ok_or("Expected world object")?;
    root.remove("default");
    let layers = root.remove("layouts").ok_or("Missing layouts")?[layout].clone();
    let mut stamps = std::collections::BTreeSet::new();
    let biomes = root
        .get_mut("biomes")
        .and_then(|v| v.as_object_mut())
        .ok_or("Missing biomes")?;
    biomes.retain(|name, _| {
        matches!(name.as_str(), "Pines" | "Sump")
            || layers
                .as_array()
                .is_some_and(|v| v.iter().any(|id| id == name))
    });
    for biome in biomes.values_mut() {
        let b = biome.as_object_mut().ok_or("Expected biome object")?;
        for key in ["name", "guide", "rock", "rim", "icon"] {
            b.remove(key);
        }
        if let Some(list) = b.get("structures").and_then(|v| v.as_array()) {
            stamps.extend(list.iter().filter_map(|v| v.as_str()).map(str::to_owned));
        }
        if let Some(list) = b.get("landmarks").and_then(|v| v.as_array()) {
            stamps.extend(list.iter().filter_map(|v| v[0].as_str()).map(str::to_owned));
        }
    }
    root.insert("layers".into(), layers);
    root.get_mut("structures")
        .and_then(|v| v.as_object_mut())
        .ok_or("Missing structures")?
        .retain(|name, _| stamps.contains(name));
    Ok(doc.to_string())
}
impl Map {
    pub fn parse(source: &str, choice: Option<&str>) -> Result<Self, String> {
        let f: File = serde_json::from_str(source).map_err(|e| e.to_string())?;
        if f.version != 1
            || !(-3000..=-300).contains(&f.ground)
            || !(245..=2000).contains(&f.deep_start)
            || f.biomes.len() > 32
            || f.structures.len() > 64
            || f.layouts.len() > 32
            || !f.layouts.contains_key(&f.default)
        {
            return Err("Invalid world version, dimensions, counts or default layout".into());
        }
        let layout = choice.unwrap_or(&f.default);
        let layers = f
            .layouts
            .get(layout)
            .ok_or_else(|| format!("Unknown world {layout}"))?;
        for (name, ids) in &f.layouts {
            if !id(name)
                || !(1..=18).contains(&ids.len())
                || ids.iter().enumerate().any(|(i, k)| {
                    matches!(k.as_str(), "Pines" | "Sump")
                        || !f.biomes.contains_key(k)
                        || ids[..i].contains(k)
                })
            {
                return Err(format!("Invalid or duplicate layer in {name}"));
            }
        }
        let mut names = BTreeMap::new();
        let mut structures = vec![];
        for (name, rects) in f.structures {
            if !id(&name) || BUILTINS.contains(&name.as_str()) || !(1..=128).contains(&rects.len())
            {
                return Err(format!("Invalid structure {name}"));
            }
            let brushes = rects
                .into_iter()
                .map(compile_brush)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| format!("{name}: {e}"))?;
            names.insert(name, structures.len());
            structures.push(brushes);
        }
        let custom = |name: &str| {
            names
                .get(name)
                .copied()
                .ok_or_else(|| format!("Unknown structure {name}"))
        };
        let creature = |name: &str| {
            entities::catalog()
                .get(name)
                .map(|c| c.index as usize)
                .ok_or_else(|| format!("Unknown creature {name}"))
        };
        let mut all = BTreeMap::new();
        for (name, b) in f.biomes {
            let special = match name.as_str() {
                "Pines" => Some(Region::Pines),
                "Sump" => Some(Region::Sump),
                _ => None,
            };
            if !id(&name)
                || !label(&b.name, 22)
                || !label(&b.guide, 90)
                || b.icon.is_some_and(|icon| icon.iter().any(|row| *row > 127))
                || special.is_some_and(|s| b.style != s || b.height.is_some())
                || special.is_none()
                    && (b.style == Region::Pines || !(260..=3000).contains(&b.height.unwrap_or(0)))
                || b.scale.iter().any(|s| !(10.0..=400.).contains(s))
                || !(0.0..=0.5).contains(&b.opening)
                || !(0.5..=1.2).contains(&b.pocket_threshold)
                || !(0.0..=1.).contains(&b.ore_width)
                || !(1..=7).contains(&b.deposits.len())
                || b.pockets
                    .as_ref()
                    .is_some_and(|p| !(1..=24).contains(&p.len()))
                || b.structures.len() > 24
                || b.props.len() > 5
                || b.creatures.as_ref().is_some_and(|v| v.len() > 10)
                || b.encounters.len() > 32
                || b.landmarks.len() > 24
            {
                return Err(format!(
                    "Invalid biome {name}, check style, dimensions and list limits"
                ));
            }
            let list = |v: &[String]| v.iter().map(|s| material(s)).collect::<Result<Vec<_>, _>>();
            let deposits = list(&b.deposits)?;
            let pockets = list(b.pockets.as_deref().unwrap_or(&b.deposits))?;
            let mut choices = vec![];
            for s in b.structures {
                let choice = match BUILTINS.iter().position(|k| *k == s) {
                    Some(6) => return Err("The start landing is reserved".into()),
                    Some(i) => Structure::Builtin(i as u8),
                    None => Structure::Custom(custom(&s)?),
                };
                choices.push(choice)
            }
            let mut landmarks = vec![];
            for (s, x, y) in b.landmarks {
                if x.unsigned_abs() > 4096
                    || y.unsigned_abs() > 4096
                    || (x.abs() < 77 && y.abs() < 80)
                {
                    return Err(format!(
                        "Invalid landmark offset or overlap with arrival in {name}"
                    ));
                }
                landmarks.push((custom(&s)?, (x, y)))
            }
            let mut encounters = vec![];
            for (s, x, y) in b.encounters {
                if x.unsigned_abs() > 4096
                    || y.unsigned_abs() > 4096
                    || (x.abs() < 16 && y.abs() < 16)
                {
                    return Err(format!("Invalid encounter offset in {name}"));
                }
                encounters.push((creature(&s)?, (x, y)))
            }
            let creatures = b
                .creatures
                .map(|v| v.iter().map(|s| creature(s)).collect::<Result<Vec<_>, _>>())
                .transpose()?;
            all.insert(
                name.clone(),
                Biome {
                    id: name,
                    index: 0,
                    style: b.style,
                    name: b.name,
                    guide: b.guide,
                    bottom: b.height.unwrap_or_default(),
                    site: V::ZERO,
                    scale: b.scale,
                    opening: b.opening,
                    pocket_threshold: b.pocket_threshold,
                    ore_width: b.ore_width,
                    rock: color(b.rock)?,
                    rim: color(b.rim)?,
                    icon: b.icon,
                    deposits,
                    pockets,
                    structures: choices,
                    props: b.props,
                    creatures,
                    encounters,
                    landmarks,
                },
            );
        }
        let mut biomes = vec![];
        let mut bottom = f.deep_start;
        for name in ["Pines", "Sump"]
            .into_iter()
            .chain(layers.iter().map(String::as_str))
        {
            let mut b = all
                .remove(name)
                .ok_or_else(|| format!("Missing biome {name}"))?;
            b.index = biomes.len() as u8;
            let (end, site) = match name {
                "Pines" => (f.ground + 75, f.ground),
                "Sump" => (f.deep_start, 96),
                _ => {
                    let base = bottom;
                    bottom += b.bottom;
                    (bottom, base + b.bottom / 2 + 10)
                }
            };
            b.site = v(144., site as f32);
            b.bottom = end;
            biomes.push(b);
        }
        // Ignore whitespace and JSON object order. Keep the historical seed paths for the stock world.
        let normalized = recipe(source, layout)?;
        let key = if layout == "classic" && normalized == recipe(DEFAULT, "classic")? {
            0
        } else {
            crc32fast::hash(format!("{layout}/{normalized}").as_bytes()).max(1)
        };
        Ok(Map {
            layout: layout.into(),
            key,
            ground: f.ground,
            deep_start: f.deep_start,
            period: bottom - f.deep_start,
            biomes,
            structures,
        })
    }
    #[inline]
    fn depth(&self, y: i32) -> i32 {
        if y < self.deep_start {
            y
        } else {
            self.deep_start + (y - self.deep_start) % self.period
        }
    }
    #[inline]
    pub fn at(&self, y: i32) -> &Biome {
        let depth = self.depth(y);
        &self.biomes[self.biomes.partition_point(|b| b.bottom <= depth)]
    }
    pub fn edge(&self, y: i32) -> i32 {
        y + (self.at(y).bottom - self.depth(y))
    }
    pub fn style(&self, region: Region) -> Option<&Biome> {
        self.biomes.iter().find(|b| b.style == region)
    }
}
pub fn active() -> &'static Map {
    shared()
}
pub(crate) fn shared() -> &'static Arc<Map> {
    MAP.get_or_init(|| Arc::new(Map::parse(DEFAULT, None).expect("bundled world")))
}
pub fn load(root: &Path, choice: Option<&str>, seed: u32) -> Result<(), String> {
    let text = match std::fs::read_to_string(root.join("world.json")) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DEFAULT.into(),
        Err(e) => return Err(e.to_string()),
    };
    let map = Map::parse(text.trim_start_matches('\u{feff}'), choice)?;
    if map.key != 0 {
        check_site(&map, seed, mine::START)?;
    }
    install(map)
}
pub(crate) fn install(map: Map) -> Result<(), String> {
    MAP.set(Arc::new(map))
        .map_err(|_| "World already initialized".into())
}
pub(crate) fn check_site(map: &Map, seed: u32, site: V) -> Result<(), String> {
    let (sx, sy) = cell(site);
    use terrain::{CH, CW};
    let mut n = 0;
    for key in mine::keys((
        sx.div_euclid(CW) - mine::GRID.0 / 2,
        sy.div_euclid(CH) - mine::GRID.1 / 2,
    )) {
        let page = terrain::generate_with(map, seed, key);
        n += page.p.len();
        if n > fluid::LIMIT {
            return Err("Landing exceeds the particle budget".into());
        }
        if (sx - 2..=sx + 2).any(|x| {
            (sy - 10..sy).any(|y| {
                let (i, j) = (x - key.0 * CW, y - key.1 * CH);
                (0..CW).contains(&i)
                    && (0..CH).contains(&j)
                    && page.cells[(i + CW * j) as usize] != AIR
            })
        }) {
            return Err("The landing is obstructed".into());
        }
    }
    Ok(())
}

pub fn check(seed: u32) -> Result<(), String> {
    let map = active();
    println!("World {}   seed {}   key {:08x}", map.layout, seed, map.key);
    let mut game = mine::Mine::new(seed);
    for b in &map.biomes {
        game.visit(b);
        if game.blocked || game.pos != b.site || game.solid(game.pos) {
            return Err(format!(
                "{}: travel failed, blocked arrival or particle budget exceeded",
                b.id
            ));
        }
        println!(
            "{}   y={}   {} particles   {} creatures",
            b.id,
            b.site.y,
            game.world.p.len(),
            game.wildlife.mobs.len()
        );
    }
    Ok(())
}
