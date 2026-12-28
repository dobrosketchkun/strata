//! Each revision compiles to an immutable map that a playtest can share.
use super::*;
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{fs, io::Write, path::PathBuf};
use tempfile::NamedTempFile;

#[derive(Clone)]
pub struct Selection {
    pub layout: String,
    pub biome: String,
    pub stamp: String,
}

#[derive(Clone)]
struct Version {
    doc: Value,
    selection: Selection,
}

pub struct Draft {
    path: PathBuf,
    original: Option<String>,
    saved: Value,
    current: Version,
    undo: Vec<Version>,
    redo: Vec<Version>,
    pub map: Arc<Map>,
    pub revision: u64,
}
fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(text.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
pub fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

impl Draft {
    pub fn open(root: &Path, choice: Option<&str>) -> Result<Self, String> {
        let path = root.join("world.json");
        let original = read(&path)?;
        let source = original
            .as_deref()
            .unwrap_or(DEFAULT)
            .trim_start_matches('\u{feff}');
        let map = Map::parse(source, choice)?;
        let doc: Value = serde_json::from_str(source).map_err(|e| e.to_string())?;
        let b = &map.biomes[2];
        let stamp = doc["biomes"][&b.id]["landmarks"][0][0]
            .as_str()
            .map(str::to_owned)
            .or_else(|| keys(&doc["structures"]).into_iter().next())
            .unwrap_or_default();
        let selection = Selection {
            layout: map.layout.clone(),
            biome: b.id.clone(),
            stamp,
        };
        Ok(Self {
            path,
            original,
            saved: doc.clone(),
            current: Version { doc, selection },
            undo: vec![],
            redo: vec![],
            map: Arc::new(map),
            revision: 0,
        })
    }
    pub fn doc(&self) -> &Value {
        &self.current.doc
    }
    pub fn sel(&self) -> &Selection {
        &self.current.selection
    }
    pub fn dirty(&self) -> bool {
        self.current.doc != self.saved
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn selected(&self) -> &Biome {
        self.map
            .biomes
            .iter()
            .find(|b| b.id == self.sel().biome)
            .unwrap()
    }
    pub fn definition(&self) -> &Value {
        &self.doc()["biomes"][&self.sel().biome]
    }
    pub fn select_biome(&mut self, i: usize) {
        self.current.selection.biome = self.map.biomes[i].id.clone();
    }
    pub fn select_stamp(&mut self, name: String) {
        self.current.selection.stamp = name
    }
    pub fn select_layout(&mut self, name: &str) -> Result<(), String> {
        let map = Map::parse(&self.doc().to_string(), Some(name))?;
        self.current.selection.layout = map.layout.clone();
        self.map = Arc::new(map);
        self.select_biome(2);
        self.revision += 1;
        Ok(())
    }
    fn commit(&mut self, next: Version) -> Result<Version, String> {
        let map = Map::parse(&next.doc.to_string(), Some(&next.selection.layout))?;
        if !map.biomes.iter().any(|b| b.id == next.selection.biome) {
            return Err("Select an active biome".into());
        }
        self.map = Arc::new(map);
        self.revision += 1;
        Ok(std::mem::replace(&mut self.current, next))
    }
    pub fn change(&mut self, edit: impl FnOnce(&mut Value, &mut Selection)) -> Result<(), String> {
        let mut next = self.current.clone();
        edit(&mut next.doc, &mut next.selection);
        if next.doc == self.current.doc {
            return Ok(());
        }
        let old = self.commit(next)?;
        if self.undo.len() == 64 {
            self.undo.remove(0);
        }
        self.undo.push(old);
        self.redo.clear();
        Ok(())
    }
    pub fn history(&mut self, redo: bool) -> Result<(), String> {
        let entry = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(next) = entry {
            let prev = self.commit(next)?;
            if redo {
                self.undo.push(prev)
            } else {
                self.redo.push(prev)
            }
        }
        Ok(())
    }
    pub fn insert_biome(&mut self, name: &str) -> Result<(), String> {
        self.change(|doc, s| {
            let layers = doc["layouts"][&s.layout].as_array_mut().unwrap();
            let after = layers
                .iter()
                .position(|v| v == &s.biome)
                .map_or(0, |i| i + 1);
            layers.insert(after, json!(name));
            s.biome = name.into();
        })
    }
    pub fn create(&mut self, group: &str, name: &str, copy: bool) -> Result<(), String> {
        if !id(name) {
            return Err("Use 1 to 32 letters, digits or underscores".into());
        }
        if !self.doc()[group][name].is_null() {
            return Err(format!("{name} already exists"));
        }
        self.change(|doc, s| match group {
            "layouts" => {
                doc[group][name] = doc[group][&s.layout].clone();
                s.layout = name.into();
            }
            "biomes" => {
                let mut b = doc[group][&s.biome].clone();
                if matches!(s.biome.as_str(), "Pines" | "Sump") {
                    b = doc[group][doc["layouts"][&s.layout][0].as_str().unwrap()].clone();
                }
                b["name"] = json!(name.chars().take(22).collect::<String>());
                doc[group][name] = b;
                let list = doc["layouts"][&s.layout].as_array_mut().unwrap();
                let pos = list.iter().position(|v| v == &s.biome).map_or(0, |i| i + 1);
                list.insert(pos, json!(name));
                s.biome = name.into();
            }
            "structures" => {
                doc[group][name] = if copy && !s.stamp.is_empty() {
                    doc[group][&s.stamp].clone()
                } else {
                    json!([{"at":[-16,0],"size":[33,3],"paint":"wood"}])
                };
                s.stamp = name.into();
            }
            _ => unreachable!(),
        })
    }
    pub fn paint(&mut self, a: Cell, b: Cell, paint: &str) -> Result<(), String> {
        if self.sel().stamp.is_empty() {
            return Err("Create a structure first".into());
        }
        let at = (a.0.min(b.0), a.1.min(b.1));
        let size = (a.0.abs_diff(b.0) + 1, a.1.abs_diff(b.1) + 1);
        self.change(|doc, s| {
            doc["structures"][&s.stamp]
                .as_array_mut()
                .unwrap()
                .push(json!({"at":at,"size":size,"paint":paint}))
        })
    }
    pub fn top(&self, (x, y): Cell) -> Option<usize> {
        self.brushes().iter().rposition(|b| {
            (b.at.0..b.at.0 + b.size.0).contains(&x) && (b.at.1..b.at.1 + b.size.1).contains(&y)
        })
    }
    pub fn brushes(&self) -> &[Brush] {
        let Some(i) = self.doc()["structures"]
            .as_object()
            .unwrap()
            .keys()
            .position(|s| s == &self.sel().stamp)
        else {
            return &[];
        };
        &self.map.structures[i]
    }
    pub fn lift(&mut self, p: Cell) -> Result<(), String> {
        let i = self.top(p).ok_or("No rectangle here")?;
        if self.brushes().len() == 1 {
            return Err("Keep one rectangle. Paint its replacement first.".into());
        }
        self.change(|doc, s| {
            doc["structures"][&s.stamp]
                .as_array_mut()
                .unwrap()
                .remove(i);
        })
    }
    pub fn place(&mut self, group: &str, id: &str, p: Cell) -> Result<(), String> {
        if id.is_empty() {
            return Err("Choose a template first".into());
        }
        self.change(|doc, s| {
            let target = &mut doc["biomes"][&s.biome][group];
            if target.is_null() {
                *target = json!([])
            }
            target.as_array_mut().unwrap().push(json!([id, p.0, p.1]));
        })
    }
    pub fn remove(&mut self, group: &str, i: usize) -> Result<(), String> {
        self.change(|doc, s| {
            doc["biomes"][&s.biome][group]
                .as_array_mut()
                .unwrap()
                .remove(i);
        })
    }
    pub fn save(&mut self, seed: u32) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self.doc()).map_err(|e| e.to_string())? + "\n";
        // A shared structure can affect multiple layouts. Test their arrival windows before replacing anything.
        for name in keys(&self.doc()["layouts"]) {
            let map = Map::parse(&text, Some(&name))?;
            map.biomes.par_iter().try_for_each(|b| {
                check_site(&map, seed, b.site).map_err(|e| format!("{name} / {} / {e}", b.id))
            })?;
        }
        if read(&self.path)? != self.original {
            return Err("world.json changed on disk. Reopen before saving.".into());
        }
        if let Some(old) = &self.original {
            write(&self.path.with_extension("json.bak"), old)
                .map_err(|e| format!("Backup failed / {e}"))?;
        }
        write(&self.path, &text).map_err(|e| format!("Save failed / {e}"))?;
        self.original = Some(text);
        self.saved = self.current.doc.clone();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mine::{Input, Mine};

    #[test]
    fn playtest_uses_draft_for_streaming_and_resets_destruction() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Draft::open(dir.path(), Some("amber")).unwrap();
        d.paint((-6, -11), (6, -3), "Water").unwrap();
        d.place("encounters", "Wing", (31, -24)).unwrap();
        d.paint((0, 0), (0, 0), "rock").unwrap();
        d.history(false).unwrap();
        let before = d.doc().clone();
        let site = d.selected().site;
        let tank = site + v(-85., -29.);
        let check = |g: &Mine| {
            assert!(g
                .world
                .p
                .iter()
                .any(|q| q.kind == Kind::Water && cell(q.p + g.origin) == cell(tank)));
            assert!(g
                .wildlife
                .mobs
                .iter()
                .any(|m| m.profile().id == "Wing" && m.pos + g.origin == site + v(31., -24.)));
        };
        let mut g = Mine::playtest(37, d.map.clone(), d.map.biomes[0].site).unwrap();
        assert!(!point_in(tank - g.origin, xy(mine::SIZE)));
        g.visit(d.selected());
        check(&g);
        let original = g.world.cells.clone();
        g.advance(Input {
            aim: Some(site + v(0., 22.)),
            ..Input::default()
        });
        assert_eq!(g.world.tick, 1);
        assert!(g.tracer.is_some());
        assert!(g.world.cells != original);
        drop(g);
        let reset = Mine::playtest(37, d.map.clone(), site).unwrap();
        check(&reset);
        assert_eq!(reset.world.tick, 0);
        assert!(reset.world.cells == original);
        assert_eq!(d.doc(), &before);
        assert!(d.dirty() && d.can_redo() && d.can_undo());
        assert!(dir.path().read_dir().unwrap().next().is_none());
        assert_ne!(active().key, d.map.key);
    }

    #[test]
    fn playtest_rejects_a_blocked_point_without_relocating_the_miner() {
        let dir = tempfile::tempdir().unwrap();
        let d = Draft::open(dir.path(), Some("amber")).unwrap();
        let site = d.selected().site;
        let start = site - v(0., 11.);
        let g = Mine::playtest(92, d.map.clone(), start).unwrap();
        assert_eq!((g.seed, g.pos), (92, start));
        let blocked = site + v(0., 5.);
        assert!(g.solid(blocked));
        assert!(Mine::playtest(92, d.map.clone(), blocked).is_err());
        assert!(!d.dirty());
    }
    #[test]
    fn insert_existing_layer_reuses_definition_and_survives_undo() {
        let root = tempfile::tempdir().unwrap();
        let mut d = Draft::open(root.path(), Some("classic")).unwrap();
        d.insert_biome("Amber").unwrap();
        assert_eq!(d.selected().index, 3);
        assert_eq!(d.map.biomes.len(), 6);
        assert!(d.insert_biome("Amber").is_err());
        d.history(false).unwrap();
        assert_eq!(d.map.key, 0);
    }
    #[test]
    fn new_layout_layer_template_and_placements_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = Draft::open(dir.path(), Some("classic")).unwrap();
        let original = d.doc().clone();
        d.create("layouts", "trial", false).unwrap();
        d.create("biomes", "Crystals", false).unwrap();
        d.create("structures", "cistern", false).unwrap();
        d.paint((10, 0), (-10, -18), "rock").unwrap();
        d.paint((-8, -16), (8, -2), "Water").unwrap();
        assert_eq!(d.top((0, -5)), Some(2));
        assert_eq!(d.brushes()[1].size, (21, 19));
        d.lift((0, -5)).unwrap();
        assert_eq!(d.top((0, -5)), Some(1));
        d.history(false).unwrap();
        assert!(d.can_redo());
        d.place("landmarks", "cistern", (-110, 0)).unwrap();
        d.place("encounters", "Wing", (120, -55)).unwrap();
        assert!(!d.can_redo());
        d.change(|doc, s| {
            doc["biomes"][&s.biome]["opening"] = json!(0.2);
            doc["default"] = json!(s.layout);
        })
        .unwrap();
        assert_eq!(
            d.doc()["layouts"]["classic"],
            original["layouts"]["classic"]
        );
        assert_eq!(d.doc()["biomes"]["Rime"], original["biomes"]["Rime"]);
        assert!(d.dirty());
        d.save(37).unwrap();
        assert!(!d.dirty());
        let saved = Draft::open(dir.path(), None).unwrap();
        assert_eq!(saved.map.layout, "trial");
        assert_eq!(saved.doc(), d.doc());
        assert_eq!(saved.map.key, d.map.key);
        assert_eq!(saved.map.biomes[3].landmarks.len(), 1);
        assert_eq!(saved.map.biomes[3].opening, 0.2);
        assert_eq!(
            Map::parse(&d.doc().to_string(), Some("classic"))
                .unwrap()
                .key,
            0
        );
        assert!(!dir.path().join("saves").exists());
    }
    #[test]
    fn rejected_edits_and_undo_leave_the_previous_document_intact() {
        let root = tempfile::tempdir().unwrap();
        let mut d = Draft::open(root.path(), Some("amber")).unwrap();
        let before = d.doc().clone();
        assert!(d.paint((-73, 0), (10, 5), "Water").is_err());
        assert!(d.create("structures", "still", false).is_err());
        assert!(d.place("landmarks", "still", (0, 0)).is_err());
        assert!(d.place("encounters", "Unknown", (95, 0)).is_err());
        assert!(!d.dirty() && !d.can_undo());
        d.create("structures", "Another", true).unwrap();
        d.history(false).unwrap();
        assert_eq!(&before, d.doc());
        assert!(!d.dirty());
        d.history(true).unwrap();
        assert_eq!(d.sel().stamp, "Another");
        assert_eq!(
            d.doc()["structures"]["Another"],
            before["structures"]["still"]
        );
    }
    #[test]
    fn save_preserves_backup_and_refuses_external_edits_or_blocked_sites() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("world.json");
        fs::write(&path, DEFAULT).unwrap();
        let mut d = Draft::open(dir.path(), Some("amber")).unwrap();
        d.change(|doc, _| doc["biomes"]["Amber"]["name"] = json!("Foundry"))
            .unwrap();
        d.save(37).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join("world.json.bak")).unwrap(),
            DEFAULT
        );
        let first = fs::read_to_string(&path).unwrap();
        // Offset from Amber puts the still over the Sump landing.
        d.place("landmarks", "still", (17, -394)).unwrap();
        assert!(d.save(37).unwrap_err().contains("obstructed"));
        assert_eq!(fs::read_to_string(&path).unwrap(), first);
        d.history(false).unwrap();
        fs::write(&path, "external changes").unwrap();
        assert!(d.save(37).unwrap_err().contains("changed on disk"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "external changes");
    }
}
