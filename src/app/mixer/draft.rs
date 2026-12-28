use super::*;
use crate::app::pack_files::{read, staged};
use std::{fs, path::PathBuf};

struct Version {
    doc: Value,
    pack: Arc<Registry>,
}
impl Version {
    fn parse(source: &str) -> Result<Self, String> {
        let pack = Arc::new(Registry::parse(source)?);
        let doc = serde_json::from_str(source).map_err(|e| e.to_string())?;
        Ok(Self { doc, pack })
    }
}

pub(super) struct Draft {
    root: PathBuf,
    original: Option<String>,
    saved: Value,
    current: Version,
    past: Vec<Version>,
    future: Vec<Version>,
}

impl Draft {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        let original = read(&root.join("materials.json"))?;
        let current = Version::parse(
            original
                .as_deref()
                .unwrap_or(engine::materials::DEFAULT_JSON)
                .trim_start_matches('\u{feff}'),
        )?;
        Ok(Self {
            root,
            original,
            saved: current.doc.clone(),
            current,
            past: vec![],
            future: vec![],
        })
    }
    pub fn doc(&self) -> &Value {
        &self.current.doc
    }
    pub fn pack(&self) -> &Arc<Registry> {
        &self.current.pack
    }
    pub fn dirty(&self) -> bool {
        self.saved != self.current.doc
    }
    pub fn edit(&mut self, doc: Value) -> Result<(), String> {
        if doc == self.current.doc {
            return Ok(());
        }
        let next = Version::parse(&doc.to_string())?;
        self.past.push(std::mem::replace(&mut self.current, next));
        if self.past.len() > 64 {
            self.past.remove(0);
        }
        self.future.clear();
        Ok(())
    }
    pub fn can(&self, redo: bool) -> bool {
        if redo {
            !self.future.is_empty()
        } else {
            !self.past.is_empty()
        }
    }
    pub fn history(&mut self, redo: bool) {
        let (src, dst) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(version) = src.pop() {
            dst.push(std::mem::replace(&mut self.current, version))
        }
    }
    pub fn create(&mut self, template: &str, source: usize, id: &str) -> Result<usize, String> {
        if self.pack().get(id).is_some() {
            return Err("This material ID is taken".into());
        }
        let mut doc = self.doc().clone();
        let mut item = match template {
            "liquid" => {
                json!({"phase":"liquid","mass":1.0,"drag":1.0,"color":"52debb","viscosity":4})
            }
            "grain" => json!({"phase":"grain","mass":2.0,"drag":1.2,"color":"ffbf63"}),
            "gas" => {
                json!({"phase":"gas","mass":1.0,"drag":1.0,"rise":45,"color":"c3a2ff","lifetime":[4,8]})
            }
            _ => doc["materials"][source].clone(),
        };
        item["id"] = json!(id);
        item["name"] = json!(id.chars().take(14).collect::<String>());
        if template == "copy" {
            let from = doc["materials"][source]["id"].clone();
            let rules = doc["reactions"].as_array_mut().unwrap();
            for i in 0..rules.len() {
                if rules[i]["from"] == from {
                    let mut copy = rules[i].clone();
                    copy["from"] = json!(id);
                    rules.push(copy)
                }
            }
        }
        let materials = doc["materials"].as_array_mut().unwrap();
        let index = materials.len();
        materials.push(item);
        self.edit(doc)?;
        Ok(index)
    }
    pub fn save(&mut self) -> Result<(), String> {
        let path = self.root.join("materials.json");
        if read(&path)? != self.original {
            return Err("materials.json changed on disk. Reopen the editor before saving.".into());
        }
        if !self.dirty() {
            return Ok(());
        }
        let data = serde_json::to_string_pretty(self.doc()).unwrap() + "\n";
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let tmp = staged(&self.root, &data).map_err(|e| e.to_string())?;
        if let Some(old) = &self.original {
            staged(&self.root, old)
                .map_err(|e| e.to_string())?
                .persist(path.with_extension("json.bak"))
                .map_err(|e| format!("Backup failed / {e}"))?;
        }
        tmp.persist(&path).map_err(|e| e.to_string())?;
        self.original = Some(data);
        self.saved = self.doc().clone();
        // An ID exposed to other editors or saves must stay available.
        let count = self.saved["materials"].as_array().unwrap().len();
        self.past
            .retain(|v| v.doc["materials"].as_array().unwrap().len() >= count);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn create_copy_history_and_guarded_save() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Draft::open(dir.path().to_owned()).unwrap();
        let mut d = open();
        let water = d.doc()["materials"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v["id"] == "Water")
            .unwrap();
        assert!(d.create("gas", water, "Water").is_err());
        d.create("copy", water, "Twin").unwrap();
        assert!(d.doc()["reactions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["from"] == "Twin" && r["near"] == "Salt"));
        d.history(false);
        assert!(!d.dirty());
        d.history(true);
        d.save().unwrap();
        assert!(!d.can(false));
        let first = open();
        assert_eq!(first.doc(), d.doc());
        let mut bad = d.doc().clone();
        bad["materials"][water]["mass"] = json!(0);
        assert!(d.edit(bad).is_err());
        assert!(!d.dirty());
        d.create("gas", water, "Vapor").unwrap();
        d.save().unwrap();
        let backup = fs::read_to_string(dir.path().join("materials.json.bak")).unwrap();
        assert_eq!(
            &serde_json::from_str::<Value>(&backup).unwrap(),
            first.doc()
        );
        d.create("grain", water, "Flakes").unwrap();
        fs::write(dir.path().join("materials.json"), "external").unwrap();
        assert!(d.save().is_err());
        assert!(Draft::open(dir.path().to_owned()).is_err());
        assert_eq!(
            fs::read_to_string(dir.path().join("materials.json")).unwrap(),
            "external"
        );
    }
}
