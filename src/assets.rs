//! Immutable desktop assets. Validate a whole pack before publishing it.
//! No filesystem access or decoding happens in the audio callback.
use crate::monsters::Species;
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    io::Cursor,
    path::Path,
    sync::{Arc, OnceLock},
};

macro_rules! cues {
    ($($name:ident),+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Cue { $($name),+ }
        impl Cue {
            pub const ALL: &[Self] = &[$(Self::$name),+];
        }
    }
}
cues!(
    Impact, Fracture, Axle, Ignition, Blast, Kick, Hurt, Splash, Defeat, Fire, Tick, Ox, Wing, Eye,
    Spitter, Wisp, Puff, Drake
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    #[serde(deserialize_with = "palette")]
    pub colors: [u32; 4],
    pub sprite: Vec<String>,
    pub attack: Cue,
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
#[serde(deny_unknown_fields)]
struct Sound {
    file: String,
    gain: f32,
    pitch: f32,
    cooldown: u16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    #[serde(default)]
    material_sounds: bool,
    creatures: HashMap<Species, Art>,
    sounds: HashMap<Cue, Sound>,
}

pub struct Sample {
    pub rate: u32,
    pub pcm: Vec<f32>,
}
pub struct Clip {
    pub sample: Arc<Sample>,
    pub gain: f32,
    pub pitch: f32,
    pub cooldown: u16,
}
pub struct Assets {
    pub material_sounds: bool,
    pub creatures: HashMap<Species, Art>,
    pub sounds: HashMap<Cue, Clip>,
}

fn decode(bytes: &[u8]) -> Result<Sample, String> {
    let mut wav = hound::WavReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let spec = wav.spec();
    if spec.bits_per_sample != 16
        || !matches!(spec.channels, 1 | 2)
        || !(8000..=96000).contains(&spec.sample_rate)
        || !(2..=spec.sample_rate * 4).contains(&wav.duration())
    {
        return Err("expected up to four seconds of 16-bit mono or stereo PCM at 8-96 kHz".into());
    }
    let frames = wav.duration();
    let mut pcm = Vec::with_capacity(frames as usize);
    let mut data = wav.samples::<i16>();
    let mut next = || {
        data.next()
            .ok_or("missing sample")?
            .map(|s| s as f32 / 32768.)
            .map_err(|e| e.to_string())
    };
    for _ in 0..frames {
        let left = next()?;
        pcm.push(if spec.channels == 2 {
            (left + next()?) * 0.5
        } else {
            left
        });
    }
    Ok(Sample {
        rate: spec.sample_rate,
        pcm,
    })
}

impl Assets {
    fn parse(json: &str, read: impl Fn(&str) -> Result<Sample, String>) -> Result<Self, String> {
        let Manifest {
            creatures,
            sounds,
            material_sounds,
        } = serde_json::from_str(json).map_err(|e| e.to_string())?;
        use Species::*;
        for kind in [Tick, Ox, Wing, Eye, Spitter, Wisp, Puff, Drake] {
            let art = creatures
                .get(&kind)
                .ok_or_else(|| format!("missing {kind:?}"))?;
            let width = art.sprite.first().map_or(0, String::len);
            if !(1..=32).contains(&width)
                || art.sprite.len() > 32
                || art
                    .sprite
                    .iter()
                    .any(|row| row.len() != width || !row.bytes().all(|b| b".#bhsEe".contains(&b)))
            {
                return Err(format!("invalid {kind:?} sprite"));
            }
        }
        let mut samples: HashMap<&str, Arc<Sample>> = HashMap::new();
        let mut clips = HashMap::new();
        for &cue in Cue::ALL {
            let def = sounds.get(&cue).ok_or_else(|| format!("missing {cue:?}"))?;
            if !(0.0..=2.).contains(&def.gain)
                || !(0.25..=3.).contains(&def.pitch)
                || !def.file.ends_with(".wav")
                || !def.file.split('/').all(|s| {
                    !s.is_empty()
                        && s != "."
                        && s != ".."
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                })
            {
                return Err(format!("invalid {cue:?} sound"));
            }
            let sample = if let Some(s) = samples.get(def.file.as_str()) {
                s.clone()
            } else {
                let s = Arc::new(read(&def.file).map_err(|e| format!("{}: {e}", def.file))?);
                samples.insert(&def.file, s.clone());
                s
            };
            clips.insert(
                cue,
                Clip {
                    sample,
                    gain: def.gain,
                    pitch: def.pitch,
                    cooldown: def.cooldown,
                },
            );
        }
        Ok(Self {
            material_sounds,
            creatures,
            sounds: clips,
        })
    }
    fn load(root: &Path) -> Result<Self, String> {
        let json = fs::read_to_string(root.join("registry.json")).map_err(|e| e.to_string())?;
        Self::parse(&json, |file| {
            let path = root.join(file);
            if fs::metadata(&path).map_err(|e| e.to_string())?.len() > 1_600_000 {
                return Err("WAV too large".into());
            }
            decode(&fs::read(path).map_err(|e| e.to_string())?)
        })
    }
    fn bundled() -> Self {
        macro_rules! bank {
            ($($name:literal),+) => {
                |file:&str| match file {
                    $(concat!("sounds/",$name,".wav") => decode(include_bytes!(concat!("../assets/sounds/",$name,".wav"))),)+
                    _=>Err(format!("missing bundled sample {file}"))
                }
            };
        }
        Self::parse(
            include_str!("../assets/registry.json"),
            bank!(
                "impact", "snap", "latch", "ignite", "blast", "kick", "thump", "splash", "crackle",
                "shriek", "ice"
            ),
        )
        .expect("valid bundled assets")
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
    fn bundled_bank_is_complete_and_shares_samples() {
        let pack = Assets::bundled();
        assert!(!pack.material_sounds);
        for art in pack.creatures.values() {
            for material in [Cue::Splash, Cue::Ignition, Cue::Fire] {
                assert!(!Arc::ptr_eq(
                    &pack.sounds[&art.attack].sample,
                    &pack.sounds[&material].sample
                ));
            }
        }
        assert_eq!(pack.creatures.len(), crate::monsters::NAMES.len());
        for clip in pack.sounds.values() {
            assert!(clip.sample.pcm.iter().any(|x| x.abs() > 0.02));
        }
        assert!(Arc::ptr_eq(
            &pack.sounds[&Cue::Wing].sample,
            &pack.sounds[&Cue::Tick].sample
        ));
    }

    #[test]
    fn external_pack_replaces_both_art_and_sound_and_rejects_invalid_edits() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut doc: serde_json::Value =
            serde_json::from_str(include_str!("../assets/registry.json")).unwrap();
        let path = root.join("registry.json");
        let write =
            |val: &serde_json::Value| fs::write(&path, serde_json::to_vec(val).unwrap()).unwrap();
        for s in doc["sounds"].as_object_mut().unwrap().values_mut() {
            s["file"] = "custom.wav".into();
        }
        doc["creatures"]["Tick"]["colors"][0] = "123456".into();
        doc["creatures"]["Tick"]["attack"] = "wisp".into();
        doc["material_sounds"] = true.into();
        write(&doc);
        assert!(Assets::load(root).is_err());
        fs::write(
            root.join("custom.wav"),
            include_bytes!("../assets/sounds/kick.wav"),
        )
        .unwrap();
        let pack = Assets::load(root).unwrap();
        assert!(pack.material_sounds);
        assert_eq!(pack.creatures[&Species::Tick].attack, Cue::Wisp);
        assert_eq!(pack.creatures[&Species::Tick].colors[0], 0x123456);
        assert!(Arc::ptr_eq(
            &pack.sounds[&Cue::Kick].sample,
            &pack.sounds[&Cue::Wisp].sample
        ));
        doc["sounds"]["blast"]["file"] = "../outside.wav".into();
        write(&doc);
        assert!(Assets::load(root).is_err());
        doc["sounds"]["blast"]["file"] = "custom.wav".into();
        doc["creatures"]["Tick"]["sprite"][0] = "z".into();
        write(&doc);
        assert!(Assets::load(root).is_err());
        assert!(decode(b"not a WAV").is_err());
    }
}
