//! Sprite and animation data. Silent previews do not need sound files.
use crate::monsters::{Motion, Species};
use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path, sync::OnceLock};

#[derive(Deserialize)]
pub struct Art {
    #[serde(deserialize_with = "palette")]
    pub colors: [u32; 4],
    pub sprite: Vec<String>,
    #[serde(default)]
    pub layers: HashMap<String, Layer>,
    #[serde(default)]
    pub(crate) animations: HashMap<Motion, Vec<Frame>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub at: [i32; 2],
    pub sprite: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub ticks: u16,
    #[serde(default)]
    pub offset: [i32; 2],
    pub layer: Option<String>,
    pub sprite: Option<Vec<String>>,
}

impl Art {
    fn validate(&self) -> bool {
        let valid_rows = |rows: &Vec<String>| {
            let width = rows.first().map_or(0, String::len);
            (1..=32).contains(&width)
                && rows.len() <= 32
                && rows
                    .iter()
                    .all(|row| row.len() == width && row.bytes().all(|b| b".#bhsEe".contains(&b)))
        };
        let valid_offset = |p: [i32; 2]| p.into_iter().all(|n| (-32..=32).contains(&n));
        valid_rows(&self.sprite)
            && self
                .layers
                .values()
                .all(|l| valid_offset(l.at) && valid_rows(&l.sprite))
            && self.animations.values().all(|c| {
                (1..=64).contains(&c.len())
                    && c.iter().all(|f| {
                        f.ticks > 0
                            && valid_offset(f.offset)
                            && f.sprite.as_ref().is_none_or(valid_rows)
                            && f.layer
                                .as_ref()
                                .is_none_or(|key| self.layers.contains_key(key))
                    })
            })
    }
    pub fn frame(&self, state: Motion, age: u32) -> Option<&Frame> {
        let clip = self
            .animations
            .get(&state)
            .or_else(|| self.animations.get(&Motion::Idle))?;
        let mut at = age % clip.iter().map(|f| u32::from(f.ticks)).sum::<u32>();
        clip.iter().find(|f| {
            if at < u32::from(f.ticks) {
                return true;
            }
            at -= u32::from(f.ticks);
            false
        })
    }
}

fn palette<'de, D: serde::Deserializer<'de>>(input: D) -> Result<[u32; 4], D::Error> {
    let mut colors = [0; 4];
    for (dst, hex) in colors.iter_mut().zip(<[String; 4]>::deserialize(input)?) {
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(serde::de::Error::custom("expected six hex digits"));
        }
        *dst = u32::from_str_radix(&hex, 16).map_err(serde::de::Error::custom)?;
    }
    Ok(colors)
}

#[derive(Deserialize)]
pub struct Assets {
    pub creatures: HashMap<Species, Art>,
}
impl Assets {
    pub(crate) fn parse(json: &str) -> Result<Self, String> {
        let pack: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        for kind in Species::ALL {
            let art = pack
                .creatures
                .get(&kind)
                .ok_or_else(|| format!("missing {kind:?}"))?;
            if !art.validate() {
                return Err(format!("invalid {kind:?} sprite or animation"));
            }
        }
        Ok(pack)
    }
    fn load(root: &Path) -> Result<Self, String> {
        let json = fs::read_to_string(root.join("registry.json")).map_err(|e| e.to_string())?;
        let mut pack = Self::parse(json.trim_start_matches('\u{feff}'))?;
        // Earlier packs contain the body sprite only. Supply the original limbs.
        if pack
            .creatures
            .values()
            .any(|art| art.animations.is_empty() && art.layers.is_empty())
        {
            for (kind, stock) in Self::bundled().creatures {
                let art = pack.creatures.get_mut(&kind).unwrap();
                if art.animations.is_empty() && art.layers.is_empty() {
                    art.layers = stock.layers;
                    art.animations = stock.animations;
                }
            }
        }
        Ok(pack)
    }
    fn bundled() -> Self {
        Self::parse(include_str!("../assets/registry.json")).expect("valid bundled sprites")
    }
}

pub fn get() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let custom = std::env::var_os("STRATA_ASSETS");
        let root = custom
            .as_deref()
            .map(Path::new)
            .unwrap_or(Path::new("asset-pack"));
        if custom.is_some() || root.join("registry.json").exists() {
            match Assets::load(root) {
                Ok(pack) => return pack,
                Err(e) => eprintln!(
                    "Cannot load {} ({e}). Using bundled assets.",
                    root.display()
                ),
            }
        }
        Assets::bundled()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_creatures_have_timed_animation_for_every_state() {
        let assets = Assets::bundled();
        for art in assets.creatures.values() {
            for state in [
                Motion::Idle,
                Motion::Moving,
                Motion::Windup,
                Motion::Attack,
                Motion::Hurt,
            ] {
                let clip = &art.animations[&state];
                let mut age = 0;
                for frame in clip {
                    assert!(std::ptr::eq(art.frame(state, age).unwrap(), frame));
                    age += frame.ticks as u32;
                    assert!(std::ptr::eq(art.frame(state, age - 1).unwrap(), frame));
                }
                assert!(std::ptr::eq(art.frame(state, age).unwrap(), &clip[0]));
            }
        }
    }
    #[test]
    fn pack_changes_frame_timing_and_body_without_sound_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("registry.json");
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../assets/registry.json")).unwrap();
        doc.as_object_mut().unwrap().remove("sounds");
        let clip = &mut doc["creatures"]["Wing"]["animations"]["idle"];
        *clip = serde_json::json!([{"ticks":2,"sprite":["E#"]},{"ticks":3,"offset":[1,2]}]);
        fs::write(&path, doc.to_string()).unwrap();
        let pack = Assets::load(dir.path()).unwrap();
        let art = &pack.creatures[&Species::Wing];
        assert_eq!(
            art.frame(Motion::Idle, 6).unwrap().sprite.as_ref().unwrap()[0],
            "E#"
        );
        assert_eq!(art.frame(Motion::Idle, 2).unwrap().offset, [1, 2]);
        for bad in [
            r#"{"ticks":0}"#,
            r#"{"ticks":1,"layer":"missing"}"#,
            r#"{"ticks":1,"sprite":["?"]}"#,
        ] {
            doc["creatures"]["Wing"]["animations"]["idle"][0] = serde_json::from_str(bad).unwrap();
            assert!(Assets::parse(&doc.to_string()).is_err());
        }
        let wing = doc["creatures"]["Wing"].as_object_mut().unwrap();
        wing.remove("animations");
        wing.remove("layers");
        wing.insert(
            "colors".into(),
            serde_json::json!(["123456", "000000", "000000", "ffffff"]),
        );
        fs::write(&path, doc.to_string()).unwrap();
        let legacy = Assets::load(dir.path()).unwrap();
        assert_eq!(legacy.creatures[&Species::Wing].colors[0], 0x123456);
        assert!(legacy.creatures[&Species::Wing]
            .frame(Motion::Moving, 3)
            .is_some());
    }
}
