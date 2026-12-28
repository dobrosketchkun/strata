//! Compile editable construction plans into the same blueprints used by the Workshop.
use crate::{
    blueprint::{Area, Blueprint},
    props::{Capsule, Chain, Prop, HOOK},
    solids::{Cells, Piece, Pose},
    *,
};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u8,
    parts: HashMap<String, Part>,
    prefabs: Vec<Plan>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Part {
    Body {
        shape: Vec<String>,
        #[serde(default)]
        stone: bool,
        axle: Option<Cell>,
    },
    Crate {},
    Keg {
        #[serde(default)]
        armed: bool,
    },
    Weight {
        length: u16,
        links: u8,
    },
    Capsule {
        material: String,
        count: u16,
        kick: u8,
        impact: u8,
        blast: u8,
        #[serde(default)]
        armed: bool,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    name: String,
    size: Cell,
    #[serde(default)]
    blocks: Vec<Block>,
    #[serde(default)]
    parts: Vec<Placement>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Block {
    at: Cell,
    size: Cell,
    material: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    id: String,
    part: String,
    at: Cell,
    release: Option<String>,
    script: Option<String>,
    #[serde(default)]
    spin: f32,
}

pub struct Prefab {
    pub name: String,
    pub blueprint: Blueprint,
}

fn inside((x, y): Cell, (w, h): Cell) -> bool {
    (0..w).contains(&x) && (0..h).contains(&y)
}

fn material(id: &str) -> Result<Kind, String> {
    materials::registry()
        .get(id)
        .ok_or_else(|| format!("Unknown particle {id}"))
}

enum Template {
    Body(Cells, bool, Option<Cell>),
    Prop(Prop),
}

impl Part {
    fn compile(self) -> Result<Template, String> {
        let prop = match self {
            Self::Body { shape, stone, axle } => {
                let width = shape.first().map_or(0, String::len);
                if !(1..=320).contains(&width)
                    || !(1..=180).contains(&shape.len())
                    || shape.iter().any(|line| {
                        line.len() != width || !line.bytes().all(|c| matches!(c, b'.' | b'#'))
                    })
                {
                    return Err("Expected rectangular rows of # and .".into());
                }
                let mut cells = Cells::new();
                for (y, row) in shape.iter().enumerate() {
                    for (x, c) in row.bytes().enumerate() {
                        if c == b'#' {
                            cells.insert((x as i32, y as i32));
                        }
                    }
                }
                if cells.is_empty() || axle.is_some_and(|a| !cells.contains(&a)) {
                    return Err("Empty body or unsupported axle".into());
                }
                // A disconnected mask would create an invisible link across empty space.
                let mut queue = vec![*cells.iter().next().unwrap()];
                let mut seen = Cells::new();
                while let Some((x, y)) = queue.pop() {
                    if !seen.insert((x, y)) {
                        continue;
                    }
                    for (i, j) in solids::DIR {
                        if cells.contains(&(x + i, y + j)) {
                            queue.push((x + i, y + j));
                        }
                    }
                }
                if seen.len() != cells.len() {
                    return Err("Disconnected body".into());
                }
                return Ok(Template::Body(cells, stone, axle));
            }
            Self::Crate {} => Prop::Crate,
            Self::Keg { armed } => Prop::Keg { armed },
            Self::Weight { length, links } => Prop::Weight(Some(Chain {
                anchor: V::ZERO,
                length: length as f32,
                links,
            })),
            Self::Capsule {
                material: id,
                count,
                kick,
                impact,
                blast,
                armed,
            } => Prop::Capsule(Capsule {
                material: material(&id)?,
                count,
                kick,
                impact,
                blast,
                armed,
            }),
        };
        if !prop.valid() {
            return Err("Invalid prop settings".into());
        }
        Ok(Template::Prop(prop))
    }
}

impl Plan {
    fn compile(&self, templates: &HashMap<String, Template>) -> Result<Blueprint, String> {
        let (w, h) = self.size;
        if !(3..=320).contains(&w)
            || !(3..=180).contains(&h)
            || self.parts.len() > 128
            || self.blocks.len() > 256
        {
            return Err("Invalid dimensions or too many parts".into());
        }
        let mut world = World::new(self.size, 7);
        let mut used = HashSet::new();
        for block in &self.blocks {
            let (x, y) = block.at;
            let (a, b) = block.size;
            if !inside((x, y), self.size) || !(1..=w - x).contains(&a) || !(1..=h - y).contains(&b)
            {
                return Err("Block outside design".into());
            }
            for i in x..x + a {
                for j in y..y + b {
                    if !used.insert((i, j)) {
                        return Err("Overlapping blocks".into());
                    }
                }
            }
            match block.material.as_str() {
                "stone" => world.rect(x, y, a, b, ROCK),
                "timber" => world.rect(x, y, a, b, WOOD),
                "wall" => world.rect(x, y, a, b, WALL),
                "lamp" => world.rect(x, y, a, b, LAMP),
                id => world.fill(x, y, a, b, material(id)?),
            }
        }
        let mut handles = HashMap::new();
        for p in &self.parts {
            if p.id.is_empty()
                || !inside(p.at, self.size)
                || p.spin.abs() > 30.
                || !p.spin.is_finite()
            {
                return Err("Invalid placement or spin".into());
            }
            let at = xy(p.at);
            let handle = match templates
                .get(&p.part)
                .ok_or_else(|| format!("Unknown part {}", p.part))?
            {
                Template::Body(cells, stone, pivot) => {
                    let mut body = Piece::new(cells.clone(), *stone);
                    body.pivot = *pivot;
                    let pos = at + body.origin;
                    world.rigid.insert(
                        body,
                        Pose {
                            pos,
                            spin: p.spin,
                            ..Default::default()
                        },
                    )
                }
                Template::Prop(prop) => {
                    if p.spin != 0. {
                        return Err("Only bodies accept initial spin".into());
                    }
                    let mut prop = *prop;
                    let pos = at
                        + V::splat(match prop {
                            Prop::Crate => 5.,
                            Prop::Keg { .. } => 4.,
                            _ => 4.5,
                        });
                    if let Some(chain) = prop.chain() {
                        // Keep a hook in its supporting cell through all four rotations.
                        let anchor = center(cell(pos + HOOK - V::Y * chain.length));
                        if !point_in(anchor, xy(self.size)) || world.at(cell(anchor)) == AIR {
                            return Err("Hanging weight needs a solid anchor".into());
                        }
                        prop.map_anchor(|_| anchor);
                    }
                    prop.spawn(&mut world, pos)
                }
            };
            if let Some(name) = &p.script {
                let instance = script::Instance::new(name)?;
                world.rigid.parts.get_mut(&handle).unwrap().script = Some(instance);
            }
            for &(dx, dy) in &world.rigid.parts[&handle].cells {
                let c = (p.at.0 + dx, p.at.1 + dy);
                if !inside(c, self.size) || !used.insert(c) {
                    return Err(format!("Blocked or clipped part {}", p.id));
                }
            }
            if handles.insert(&p.id, handle).is_some() {
                return Err(format!("Duplicate placement {}", p.id));
            }
        }
        for p in &self.parts {
            if let Some(id) = &p.release {
                let target = handles
                    .get(id)
                    .ok_or_else(|| format!("Missing target {id}"))?;
                let gate = &world.rigid.parts[target];
                if id == &p.id || gate.pivot.is_none() {
                    return Err("Release must target another pinned part".into());
                }
                let target = gate.id();
                world.rigid.parts.get_mut(&handles[&p.id]).unwrap().target = Some(target);
            }
        }
        if used.is_empty() {
            return Err("Empty design".into());
        }
        Ok(Blueprint::capture(
            &world,
            Area {
                origin: (0, 0),
                size: self.size,
            },
        )?)
    }
}

pub fn compile(json: &str) -> Result<Vec<Prefab>, String> {
    let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if file.version != 1 || file.parts.len() > 128 || !(1..=64).contains(&file.prefabs.len()) {
        return Err("Expected version 1, up to 128 parts and 1 to 64 prefabs".into());
    }
    let mut templates = HashMap::new();
    for (id, part) in file.parts {
        let t = part.compile().map_err(|e| format!("{id}: {e}"))?;
        templates.insert(id, t);
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for plan in file.prefabs {
        if plan.name.trim().is_empty()
            || plan.name.chars().count() > 24
            || plan.name.chars().any(char::is_control)
            || !seen.insert(plan.name.clone())
        {
            return Err("Invalid or duplicate prefab name".into());
        }
        let blueprint = plan
            .compile(&templates)
            .map_err(|e| format!("{}: {e}", plan.name))?;
        out.push(Prefab {
            name: plan.name,
            blueprint,
        });
    }
    Ok(out)
}
