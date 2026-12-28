//! Preserve source fields (including optional audio metadata) and compile edits
//! through the same validators as the game before exposing a new revision.
use super::*;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const FILES: [&str; 6] = [
    "creatures.json",
    "registry.json",
    "prefabs.json",
    "behaviors.rhai",
    "expedition.json",
    "expedition.rhai",
];
const DEFAULTS: [&str; 6] = [
    entities::CREATURES,
    include_str!("../../../assets/registry.json"),
    entities::PLANS,
    entities::SCRIPTS,
    crate::powers::BOOK,
    crate::powers::SOURCE,
];

fn read(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{} / {e}", path.display())),
    }
}
fn staged(root: &Path, data: &str) -> io::Result<NamedTempFile> {
    let mut tmp = NamedTempFile::new_in(root)?;
    tmp.write_all(data.as_bytes())?;
    tmp.as_file().sync_all()?;
    Ok(tmp)
}

struct Revision {
    file: usize,
    doc: Value,
}
pub(super) struct Pack {
    root: PathBuf,
    originals: Vec<Option<String>>,
    saved: Vec<Value>,
    pub docs: Vec<Value>,
    pub catalog: entities::Catalog,
    pub art: assets::Assets,
    pub brains: Vec<String>,
    undo: Vec<Revision>,
    redo: Vec<Revision>,
}
fn source(files: &[Option<String>], i: usize) -> &str {
    files[i]
        .as_deref()
        .unwrap_or(DEFAULTS[i])
        .trim_start_matches('\u{feff}')
}
fn compile(
    files: &[Option<String>],
    actors: &Value,
    plans: &Value,
) -> Result<entities::Catalog, String> {
    entities::Catalog::with_pack(
        &actors.to_string(),
        &plans.to_string(),
        source(files, 3),
        source(files, 4),
        source(files, 5),
    )
}
impl Pack {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        let originals = FILES
            .iter()
            .map(|f| read(&root.join(f)))
            .collect::<Result<Vec<_>, _>>()?;
        let mut docs = (0..3)
            .map(|i| {
                serde_json::from_str::<Value>(source(&originals, i))
                    .map_err(|e| format!("{} / {e}", FILES[i]))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let catalog = compile(&originals, &docs[0], &docs[2])?;
        let stock: Value = serde_json::from_str(DEFAULTS[1]).unwrap();
        // Resolve legacy body-only packs just as Assets::load does.
        for (id, a) in docs[1]["creatures"]
            .as_object_mut()
            .ok_or("Missing sprite library")?
        {
            if ["animations", "layers"]
                .iter()
                .all(|k| a[*k].is_null() || a[*k].as_object().is_some_and(|m| m.is_empty()))
                && a.is_object()
            {
                for k in ["animations", "layers"] {
                    a[k] = stock[id][k].clone();
                }
            }
        }
        let art = assets::Assets::parse(&docs[1].to_string())?;
        let rules = &catalog.rules;
        let brains = rules
            .director
            .names()
            .iter()
            .filter(|s| {
                !rules
                    .abilities
                    .iter()
                    .chain(&rules.events)
                    .any(|e| e.script == **s)
                    && rules
                        .director
                        .check(s, engine::script::Role::Creature)
                        .is_ok()
            })
            .cloned()
            .collect();
        Ok(Self {
            root,
            originals,
            saved: docs.clone(),
            docs,
            catalog,
            art,
            brains,
            undo: vec![],
            redo: vec![],
        })
    }
    fn swap(&mut self, file: usize, doc: Value) -> Result<Revision, String> {
        match file {
            0 => self.catalog = compile(&self.originals, &doc, &self.docs[2])?,
            1 => self.art = assets::Assets::parse(&doc.to_string())?,
            _ => self.catalog = compile(&self.originals, &self.docs[0], &doc)?,
        }
        Ok(Revision {
            file,
            doc: std::mem::replace(&mut self.docs[file], doc),
        })
    }
    pub fn edit(&mut self, file: usize, doc: Value) -> Result<(), String> {
        if self.docs[file] != doc {
            let old = self.swap(file, doc)?;
            if self.undo.len() == 64 {
                self.undo.remove(0);
            }
            self.undo.push(old);
            self.redo.clear();
        }
        Ok(())
    }
    pub fn can(&self, redo: bool) -> bool {
        !(if redo { &self.redo } else { &self.undo }).is_empty()
    }
    pub fn history(&mut self, redo: bool) -> Result<(), String> {
        let Some(r) = (if redo { &mut self.redo } else { &mut self.undo }).pop() else {
            return Ok(());
        };
        let prev = self.swap(r.file, r.doc)?;
        (if redo { &mut self.undo } else { &mut self.redo }).push(prev);
        Ok(())
    }
    pub fn dirty(&self) -> bool {
        self.saved != self.docs
    }
    pub fn save(&mut self) -> Result<(), String> {
        let mut changes = vec![];
        for (i, name) in FILES.iter().enumerate() {
            let path = self.root.join(name);
            if read(&path)? != self.originals[i] {
                return Err(format!(
                    "{name} changed on disk. Reopen the editor before saving."
                ));
            }
            if i < 3 && self.saved[i] != self.docs[i] {
                let text = serde_json::to_string_pretty(&self.docs[i]).unwrap() + "\n";
                changes.push((i, path, text));
            }
        }
        if changes.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let mut pending = vec![];
        for (i, path, text) in changes {
            let tmp = staged(&self.root, &text).map_err(|e| e.to_string())?;
            if let Some(old) = &self.originals[i] {
                staged(&self.root, old)
                    .map_err(|e| e.to_string())?
                    .persist(path.with_extension("json.bak"))
                    .map_err(|e| format!("Backup failed / {e}"))?;
            }
            pending.push((i, path, text, tmp));
        }
        // Each file remains independently loadable. Track successful writes so
        // retrying a partial save never overwrites the previous backup.
        for (i, path, text, tmp) in pending {
            tmp.persist(path).map_err(|e| {
                format!(
                    "Could not save {} / {e}. Remaining edits are unsaved.",
                    FILES[i]
                )
            })?;
            self.originals[i] = Some(text);
            self.saved[i] = self.docs[i].clone();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_files_round_trip_with_history_and_preserve_audio() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        fs::write(dir.join(FILES[1]), DEFAULTS[1]).unwrap();
        let mut p = Pack::open(dir.into()).unwrap();
        assert!(p.brains.contains(&"seed_dance".to_owned()));
        assert!(!p.brains.contains(&"frost_jet".to_owned()));
        let mut actors = p.docs[0].clone();
        let i = actors::variant(&mut actors, 2);
        actors["creatures"][i]["brain"] = json!("seed_dance");
        actors["creatures"][i]["name"] = json!("Mist bat");
        let id = actors["creatures"][i]["id"].clone();
        actors["regions"]["Pines"].as_array_mut().unwrap().push(id);
        p.edit(0, actors).unwrap();
        let mut registry = p.docs[1].clone();
        let art = &mut registry["creatures"]["Wing"];
        art["animations"]["moving"][0]["ticks"] = json!(19);
        art["animations"]["moving"][0]["sprite"] = json!(["#E#", "bbb"]);
        p.edit(1, registry).unwrap();
        let mut plans = p.docs[2].clone();
        let plan = props::add_plan(&mut plans, Some(3));
        plans["prefabs"][plan]["name"] = json!("Wet charge");
        plans["parts"]["ice_bomb"]["material"] = json!("Water");
        p.edit(2, plans).unwrap();
        for _ in 0..3 {
            p.history(false).unwrap();
        }
        assert!(!p.dirty());
        for _ in 0..3 {
            p.history(true).unwrap();
        }
        p.save().unwrap();
        assert!(!p.dirty());
        let reloaded = Pack::open(dir.into()).unwrap();
        assert_eq!(p.docs, reloaded.docs);
        assert_eq!(reloaded.catalog.creatures[i].name, "Mist bat");
        assert_eq!(reloaded.catalog.prefabs[plan].name, "Wet charge");
        assert_eq!(
            reloaded.art.creatures[&Species::Wing]
                .frame(Motion::Moving, 18)
                .unwrap()
                .sprite
                .as_ref()
                .unwrap()[0],
            "#E#"
        );
        let original: Value = serde_json::from_str(DEFAULTS[1]).unwrap();
        assert_eq!(reloaded.docs[1]["sounds"], original["sounds"]);
        assert_eq!(
            fs::read_to_string(dir.join("registry.json.bak")).unwrap(),
            DEFAULTS[1]
        );
        assert!(!dir.join("world.json").exists());
    }
    #[test]
    fn invalid_edits_and_external_changes_are_not_written() {
        let root = tempfile::tempdir().unwrap();
        let mut p = Pack::open(root.path().into()).unwrap();
        for (idx, path, v) in [
            (0, "/creatures/0/name", json!("")),
            (1, "/creatures/Tick/animations/idle/0/ticks", json!(0)),
            (2, "/prefabs/0/parts/1/at", json!([0, 133])),
        ] {
            let mut doc = p.docs[idx].clone();
            *doc.pointer_mut(path).unwrap() = v;
            assert!(p.edit(idx, doc).is_err());
            assert!(!p.dirty() && !p.can(false));
        }
        let mut doc = p.docs[0].clone();
        doc["creatures"][0]["health"] = json!(80);
        p.edit(0, doc).unwrap();
        fs::write(root.path().join("prefabs.json"), "external").unwrap();
        assert!(p.save().unwrap_err().contains("changed on disk"));
        assert!(!root.path().join("creatures.json").exists());
        assert!(p.dirty());
    }
}
