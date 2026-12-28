use super::*;
use crate::app::pack_files::{read, staged};
use std::collections::BTreeMap;

pub(super) const SOURCES: [(&str, &str); 8] = [
    ("world.json", worldgen::DEFAULT),
    ("materials.json", engine::materials::DEFAULT_JSON),
    ("creatures.json", entities::CREATURES),
    (
        "registry.json",
        include_str!("../../../assets/registry.json"),
    ),
    ("prefabs.json", entities::PLANS),
    ("expedition.json", crate::powers::BOOK),
    ("expedition.rhai", crate::powers::SOURCE),
    ("behaviors.rhai", entities::SCRIPTS),
];

pub(super) fn source(root: &Path, index: usize) -> Result<String, String> {
    let (file, builtin) = SOURCES[index];
    Ok(read(&root.join(file))?.unwrap_or_else(|| builtin.into()))
}

pub(super) fn stamp(root: &Path) -> Vec<Option<(u64, std::time::SystemTime)>> {
    SOURCES
        .iter()
        .map(|(name, _)| {
            let m = fs::metadata(root.join(name)).ok()?;
            Some((m.len(), m.modified().ok()?))
        })
        .collect()
}

// All editable game definitions live in these eight files. Never copy
// checkpoints, local preferences, unrelated files or previous backups.
pub(super) fn snapshot(
    dest: &Path,
    from: Option<&Path>,
    draft: &[(&str, &Value)],
) -> Result<(), String> {
    fs::create_dir(dest).map_err(|e| e.to_string())?;
    for (i, (name, builtin)) in SOURCES.iter().enumerate() {
        let text = if let Some((_, value)) = draft.iter().find(|(key, _)| key == name) {
            value.to_string()
        } else if let Some(root) = from {
            source(root, i)?
        } else {
            builtin.to_string()
        };
        fs::write(dest.join(name), text).map_err(|e| format!("{name} / {e}"))?
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub(super) struct Options {
    pub seed: u32,
    pub layout: Option<String>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 37,
            layout: None,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    selected: String,
    options: BTreeMap<String, Options>,
}

#[derive(Clone)]
pub(super) struct Project {
    pub key: String,
    pub assets: PathBuf,
    pub workshop: PathBuf,
}
impl Project {
    pub fn name(&self) -> &str {
        if self.key.is_empty() {
            "Current pack"
        } else {
            &self.key
        }
    }
}

pub(super) struct Library {
    pub projects: Vec<Project>,
    pub index: usize,
    dir: PathBuf,
    settings: Settings,
}
pub(super) fn valid_name(name: &str) -> bool {
    (1..=36).contains(&name.chars().count())
        && name.trim() == name
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        && !matches!(
            name.to_uppercase().as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CURRENT PACK"
        )
        && !["COM", "LPT"].iter().any(|prefix| {
            name.to_uppercase()
                .strip_prefix(prefix)
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        })
}

impl Library {
    pub fn open(dir: PathBuf, active: PathBuf) -> Result<Self, String> {
        let settings: Settings = read(&dir.join("studio.json"))?
            .map(|s| serde_json::from_str(&s).map_err(|e| format!("studio.json / {e}")))
            .transpose()?
            .unwrap_or_default();
        let mut lib = Self {
            projects: vec![Project {
                key: String::new(),
                assets: active,
                workshop: dir.join(".current-workshop"),
            }],
            index: 0,
            dir,
            settings,
        };
        lib.scan()?;
        Ok(lib)
    }
    pub fn scan(&mut self) -> Result<(), String> {
        let mut list = vec![self.projects[0].clone()];
        if self.dir.exists() {
            for entry in fs::read_dir(&self.dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let key = entry.file_name().to_string_lossy().into_owned();
                let assets = entry.path().join("asset-pack");
                if !key.starts_with('.')
                    && entry.file_type().is_ok_and(|t| t.is_dir())
                    && assets.is_dir()
                {
                    list.push(Project {
                        key,
                        assets,
                        workshop: entry.path().join("workshop"),
                    });
                }
            }
        }
        list[1..].sort_by_key(|p| p.key.to_lowercase());
        self.index = list
            .iter()
            .position(|p| p.key == self.settings.selected)
            .unwrap_or(0);
        self.projects = list;
        Ok(())
    }
    pub fn current(&self) -> &Project {
        &self.projects[self.index]
    }
    pub fn options(&self) -> Options {
        self.settings
            .options
            .get(&self.current().key)
            .cloned()
            .unwrap_or_default()
    }
    pub fn select(&mut self, index: usize, options: Options) -> Result<(), String> {
        let key = self.projects[index].key.clone();
        self.settings.selected = key.clone();
        self.settings.options.insert(key, options);
        self.index = index;
        fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let data = serde_json::to_string_pretty(&self.settings).unwrap();
        staged(&self.dir, &data)
            .map_err(|e| e.to_string())?
            .persist(self.dir.join("studio.json"))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    pub fn switch(&mut self, index: usize) -> Result<(), String> {
        let options = self
            .settings
            .options
            .get(&self.projects[index].key)
            .cloned()
            .unwrap_or_default();
        self.select(index, options)
    }
    pub fn suggest(&self, export: bool) -> String {
        let dir = if export {
            self.dir.with_file_name("exports")
        } else {
            self.dir.clone()
        };
        let base = if export { "Pack" } else { "Project" };
        (1..)
            .map(|n| format!("{base} {n}"))
            .find(|name| !dir.join(name).exists())
            .unwrap()
    }
    pub fn create(&mut self, name: &str, copy: bool, export: bool) -> Result<PathBuf, String> {
        if !valid_name(name) {
            return Err("Use 1 to 36 letters, numbers, spaces, dashes or underscores.".into());
        }
        let parent = if export {
            self.dir.with_file_name("exports")
        } else {
            self.dir.clone()
        };
        fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
        let path = parent.join(name);
        if path.exists() {
            return Err(format!("{name} already exists. Choose another name."));
        }
        let tmp = tempfile::tempdir_in(&parent).map_err(|e| e.to_string())?;
        snapshot(
            &tmp.path().join("asset-pack"),
            copy.then_some(self.current().assets.as_path()),
            &[],
        )?;
        fs::rename(tmp.path(), &path).map_err(|e| e.to_string())?;
        if !export {
            let options = if copy {
                self.options()
            } else {
                Options::default()
            };
            self.scan()?;
            let index = self
                .projects
                .iter()
                .position(|p| p.key == name)
                .ok_or("Cannot find created project")?;
            self.select(index, options)?;
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn create_clone_export_and_reopen_keep_assets_and_seed_isolated() {
        let tmp = tempfile::tempdir().unwrap();
        let open =
            || Library::open(tmp.path().join("projects"), tmp.path().join("asset-pack")).unwrap();
        let mut l = open();
        for name in ["", "../outside", "a/b", "x:", "CON", " f ", "Lpt1"] {
            assert!(l.create(name, false, false).is_err())
        }
        l.create("First world", false, false).unwrap();
        let a = l.current().assets.clone();
        assert_eq!(fs::read_dir(&a).unwrap().count(), 8);
        l.select(
            l.index,
            Options {
                seed: 91,
                layout: Some("amber".into()),
            },
        )
        .unwrap();
        fs::write(a.join("world.json.bak"), "ignore").unwrap();
        fs::write(a.join("expedition.rhai"), "// custom").unwrap();
        l.create("Second", true, false).unwrap();
        let b = l.current().assets.clone();
        assert_eq!(open().options().seed, 91);
        assert_eq!(open().current().assets, b);
        assert!(l.create("First world", true, false).is_err());
        assert_eq!(source(&b, 6).unwrap(), "// custom");
        fs::write(b.join("expedition.rhai"), "// changed").unwrap();
        assert_eq!(source(&a, 6).unwrap(), "// custom");
        let path = l.create("Release", true, true).unwrap();
        assert_eq!(fs::read_dir(path.join("asset-pack")).unwrap().count(), 8);
        assert_eq!(l.current().assets, b);
        assert!(!tmp.path().join("asset-pack").exists());
    }
    #[test]
    fn partial_pack_and_unsaved_overrides_use_distinct_snapshots() {
        let tmp = tempfile::tempdir().unwrap();
        let draft = serde_json::json!({"draft":true});
        let dest = tmp.path().join("preview");
        snapshot(&dest, Some(tmp.path()), &[("expedition.json", &draft)]).unwrap();
        assert_eq!(source(&dest, 5).unwrap(), draft.to_string());
        assert_eq!(source(&dest, 0).unwrap(), worldgen::DEFAULT);
        assert!(!tmp.path().join("expedition.json").exists());
    }
}
