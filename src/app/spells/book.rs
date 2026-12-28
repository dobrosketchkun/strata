use super::super::pack_files::{read, save_json};
use super::*;
use crate::powers::{BOOK, SOURCE};
use std::path::PathBuf;

const INPUTS: [&str; 4] = [
    "expedition.json",
    "expedition.rhai",
    "materials.json",
    "creatures.json",
];
fn files(root: &std::path::Path) -> Result<Vec<Option<String>>, String> {
    INPUTS.iter().map(|name| read(&root.join(name))).collect()
}
pub(super) struct Book {
    root: PathBuf,
    inputs: Vec<Option<String>>,
    pub doc: Value,
    saved: Value,
    pub rules: Rules,
    undo: Vec<Value>,
    redo: Vec<Value>,
    pub revision: u64,
}
fn compile(doc: &Value, inputs: &[Option<String>]) -> Result<Rules, String> {
    let source = inputs[1]
        .as_deref()
        .unwrap_or(SOURCE)
        .trim_start_matches('\u{feff}');
    Rules::load(&doc.to_string(), source, &entities::catalog().creatures)
}
impl Book {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        let inputs = files(&root)?;
        let data = inputs[0]
            .as_deref()
            .unwrap_or(BOOK)
            .trim_start_matches('\u{feff}');
        let doc: Value = serde_json::from_str(data).map_err(|e| e.to_string())?;
        let rules = compile(&doc, &inputs)?;
        Ok(Self {
            root,
            inputs,
            saved: doc.clone(),
            doc,
            rules,
            undo: vec![],
            redo: vec![],
            revision: 0,
        })
    }
    pub fn dirty(&self) -> bool {
        self.doc != self.saved
    }
    fn replace(&mut self, doc: Value) -> Result<Value, String> {
        self.rules = compile(&doc, &self.inputs)?;
        self.revision += 1;
        Ok(std::mem::replace(&mut self.doc, doc))
    }
    pub fn edit(&mut self, doc: Value) -> Result<(), String> {
        if doc != self.doc {
            let prev = self.replace(doc)?;
            self.undo.push(prev);
            if self.undo.len() > 64 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        Ok(())
    }
    pub fn can(&self, redo: bool) -> bool {
        !(if redo { &self.redo } else { &self.undo }).is_empty()
    }
    pub fn history(&mut self, redo: bool) -> Result<(), String> {
        let src = if redo { &self.redo } else { &self.undo };
        if let Some(doc) = src.last() {
            let previous = self.replace(doc.clone())?;
            let (src, dst) = if redo {
                (&mut self.redo, &mut self.undo)
            } else {
                (&mut self.undo, &mut self.redo)
            };
            src.pop();
            dst.push(previous);
        }
        Ok(())
    }
    pub fn add(&mut self, list: &str, copy: Option<usize>) -> Result<usize, String> {
        let event = list == "events";
        let mut doc = self.doc.clone();
        let entries = doc[list].as_array_mut().unwrap();
        if entries.len() >= 24 {
            return Err("This list already has 24 entries".into());
        }
        let prefix = if event { "event" } else { "spell" };
        let n = (1..)
            .find(|i| {
                let id = format!("{prefix}_{i}");
                !self.rules.director.contains(&id) && !entries.iter().any(|e| e["script"] == id)
            })
            .unwrap();
        let id = format!("{prefix}_{n}");
        let hint = if event {
            "A timed burst of light."
        } else {
            "Launch a material charge toward the pointer."
        };
        let mut item = copy
            .map(|i| entries[i].clone())
            .unwrap_or_else(|| json!({"hint":hint}));
        if item["visual"].is_null() {
            item["visual"] = preset(event, item["script"].as_str().unwrap_or(""));
        }
        item["script"] = json!(id);
        item["name"] = json!(format!("{} {n}", if event { "Event" } else { "Spell" }));
        let index = entries.len();
        entries.push(item);
        self.edit(doc)?;
        Ok(index)
    }
    pub fn save(&mut self) -> Result<(), String> {
        for (i, latest) in files(&self.root)?.iter().enumerate() {
            if latest != &self.inputs[i] {
                return Err(format!(
                    "{} changed on disk. Reopen before saving.",
                    INPUTS[i]
                ));
            }
        }
        if !self.dirty() {
            return Ok(());
        }
        save_json(&self.root, INPUTS[0], &self.doc, &mut self.inputs[0])?;
        self.saved = self.doc.clone();
        // Keep stable IDs that may already have been stored in a checkpoint.
        self.undo.retain(|d| {
            LISTS.iter().all(|&key| {
                d[key].as_array().unwrap().len() >= self.saved[key].as_array().unwrap().len()
            })
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visual_pack_preserves_scripts_and_rejects_stale_edits() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Book::open(dir.path().to_owned()).unwrap();
        let mut b = open();
        let i = b.add("abilities", None).unwrap();
        let id = b.doc["abilities"][i]["script"].clone();
        assert!(b.rules.abilities.iter().any(|e| e.script == id));
        b.history(false).unwrap();
        assert!(!b.dirty());
        b.history(true).unwrap();
        b.save().unwrap();
        assert!(!b.can(false));
        assert_eq!(open().doc, b.doc);
        let mut invalid = b.doc.clone();
        invalid["abilities"][i]["visual"]["effects"][0]["material"] = json!("Bogus");
        assert!(b.edit(invalid).is_err());
        assert!(!b.dirty());
        b.add("events", None).unwrap();
        b.save().unwrap();
        assert!(dir.path().join("expedition.json.bak").exists());
        b.add("events", Some(0)).unwrap();
        let source = dir.path().join("expedition.rhai");
        assert!(!source.exists());
        std::fs::write(&source, "// another editor").unwrap();
        assert!(b.save().is_err());
        assert_eq!(
            std::fs::read_to_string(source).unwrap(),
            "// another editor"
        );
    }
}
