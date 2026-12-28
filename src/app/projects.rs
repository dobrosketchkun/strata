//! Studio coordinates immutable game catalogs. A project session shares one
//! editor window. A published pack change takes effect on the next tool switch.
use super::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::OnceLock,
};
use tempfile::TempDir;
mod home;
mod library;
mod workspace;
use library::Options;
pub(super) use workspace::Nav;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub(super) enum Page {
    World,
    Creatures,
    Animation,
    Props,
    Materials,
    Abilities,
    Events,
}
impl Page {
    const ALL: [Self; 7] = [
        Self::World,
        Self::Materials,
        Self::Creatures,
        Self::Animation,
        Self::Props,
        Self::Abilities,
        Self::Events,
    ];
    fn title(self) -> &'static str {
        match self {
            Self::World => "World",
            Self::Creatures => "Creatures",
            Self::Animation => "Animation",
            Self::Props => "Props",
            Self::Materials => "Materials",
            Self::Abilities => "Abilities",
            Self::Events => "Events",
        }
    }
    fn group(self) -> usize {
        match self {
            Self::World => 0,
            Self::Materials => 1,
            Self::Creatures | Self::Animation | Self::Props => 2,
            Self::Abilities | Self::Events => 3,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
enum Task {
    Inspect(usize),
    Open(Page, Option<usize>),
    Play(usize),
    Lab,
}
#[derive(Clone, Serialize, Deserialize)]
struct Request {
    name: String,
    options: Options,
    start: usize,
    task: Task,
    equip: Option<(bool, String)>,
}
#[derive(Serialize, Deserialize)]
struct Asset {
    label: String,
    detail: String,
    color: u32,
}
#[derive(Serialize, Deserialize)]
struct Report {
    layout: String,
    layouts: Vec<String>,
    biome: usize,
    rows: Vec<Vec<Asset>>,
    local: usize,
}
#[derive(Serialize, Deserialize)]
enum Reply {
    Overview(Report),
    Switch(Page),
    Done,
    Error(String),
}

const COVER: Cell = (300, 139);
static WORKSHOP: OnceLock<PathBuf> = OnceLock::new();
pub(super) fn workshop() -> &'static Path {
    WORKSHOP
        .get()
        .map_or_else(|| Path::new("workshop"), PathBuf::as_path)
}
struct Job {
    child: Child,
    dir: TempDir,
    task: Task,
}
impl Job {
    fn launch(
        root: &Path,
        workshop: &Path,
        request: &Request,
        draft: &[(&str, &Value)],
    ) -> Result<Self, String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let assets = if matches!(request.task, Task::Play(_) | Task::Lab) {
            let path = dir.path().join("asset-pack");
            library::snapshot(&path, Some(root), draft)?;
            path
        } else {
            root.to_owned()
        };
        let mut cmd = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        cmd.arg("--studio-task")
            .env("STRATA_ASSETS", assets)
            .env("STRATA_SESSION", dir.path())
            .env("STRATA_WORKSHOP", workshop)
            .env("STRATA_REQUEST", serde_json::to_string(request).unwrap());
        if matches!(request.task, Task::Play(_) | Task::Lab) {
            cmd.arg("--no-save");
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("Could not start Studio session / {e}"))?;
        Ok(Self {
            child,
            dir,
            task: request.task,
        })
    }
    fn poll(&mut self) -> Result<Option<Reply>, String> {
        let Some(status) = self.child.try_wait().map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        if !status.success() {
            return Err(format!("Studio session stopped / {status}"));
        }
        let result = self.dir.path().join("result.json");
        if !result.exists() {
            return Ok(Some(Reply::Done));
        }
        let bytes = fs::read(result).map_err(|e| e.to_string())?;
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| e.to_string())
    }
}

// Only the Expedition executable dispatches these internal modes. This also
// lets source builds run every tool from one cargo run invocation.
pub fn start() -> bool {
    if arg("--studio") {
        app_directory();
        macroquad::Window::from_config(config("Strata Studio / Projects", 1280, 800), home::run());
    } else if arg("--studio-task") {
        app_directory();
        let Some(folder) = std::env::var_os("STRATA_SESSION").map(PathBuf::from) else {
            return true;
        };
        let result = worker(&folder).unwrap_or_else(Reply::Error);
        reply(&folder, &result);
    } else {
        return false;
    }
    true
}
fn reply(folder: &Path, result: &Reply) {
    if let Err(e) = fs::write(
        folder.join("result.json"),
        serde_json::to_vec(result).unwrap(),
    ) {
        eprintln!("Studio status / {e}")
    }
}
fn worker(folder: &Path) -> Result<Reply, String> {
    let req: Request =
        serde_json::from_str(&std::env::var("STRATA_REQUEST").map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let root = pack_dir();
    let workshop = std::env::var_os("STRATA_WORKSHOP").ok_or("Missing project workshop")?;
    let _ = WORKSHOP.set(workshop.into());
    // Preflight the actual selected pack. Never silently substitute a bundled
    // catalog when an override is present but invalid.
    load_materials().map_err(|e| format!("materials.json / {e}"))?;
    entities::load(&root).map_err(|e| format!("Entity or gameplay pack / {e}"))?;
    entities::catalog()
        .scripts()
        .check()
        .map_err(|e| format!("behaviors.rhai / {e}"))?;
    let art = library::source(&root, 3)?;
    assets::Assets::parse(art.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("registry.json / {e}"))?;
    init_threads();
    let seed = req.options.seed;
    let choice = req.options.layout.as_deref();
    // Editors can repair blocked sites. Playtests check their chosen site
    // in Mine::playtest, which may differ from the campaign spawn.
    if matches!(req.task, Task::Open(..) | Task::Play(_)) {
        let source = library::source(&root, 0)?;
        let map = worldgen::Map::parse(source.trim_start_matches('\u{feff}'), choice)
            .map_err(|e| format!("world.json / {e}"))?;
        worldgen::install(map)?;
    }
    let title = format!("Strata Studio / {}", req.name);
    match req.task {
        Task::Inspect(index) => {
            return inspect(folder, &root, seed, choice, index).map(Reply::Overview)
        }
        Task::Open(page, focus) => {
            let nav = Nav::session(req, page, focus, folder.to_owned());
            macroquad::Window::from_config(config(&title, 1280, 856), workspace::run(nav));
            // The editor may have requested a handover to a fresh catalog.
            if folder.join("result.json").exists() {
                return serde_json::from_slice(
                    &fs::read(folder.join("result.json")).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string());
            }
        }
        Task::Lab => {
            macroquad::Window::from_config(
                config(&format!("{title} / Matter Lab"), 1264, 774),
                sandbox(),
            );
        }
        Task::Play(index) => {
            let map = worldgen::shared().clone();
            let start = map
                .biomes
                .get(index)
                .ok_or("Choose a valid start biome")?
                .site;
            let fresh = move || -> Result<Mine, String> {
                let mut game = Mine::playtest(seed, map.clone(), start)?;
                if let Some((event, id)) = &req.equip {
                    if *event {
                        game.powers.toggle(id)?
                    } else {
                        game.powers.equip(id)?
                    }
                }
                Ok(game)
            };
            let mut game = fresh()?;
            macroquad::Window::from_config(
                config(&format!("{title} / Playtest"), 1152, 772),
                async move {
                    prevent_quit();
                    while let EndRun::ResetTest =
                        play(game, progress::Progress::playtest(start), false).await
                    {
                        let Ok(next) = fresh() else { break };
                        game = next;
                        next_frame().await;
                    }
                },
            );
        }
    }
    Ok(Reply::Done)
}

fn inspect(
    folder: &Path,
    root: &Path,
    seed: u32,
    choice: Option<&str>,
    index: usize,
) -> Result<Report, String> {
    let source = library::source(root, 0)?;
    let text = source.trim_start_matches('\u{feff}');
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("world.json / {e}"))?;
    let layouts = doc["layouts"]
        .as_object()
        .ok_or("Missing world layouts")?
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let selected = choice.filter(|x| layouts.iter().any(|l| l == x));
    let map = worldgen::Map::parse(text, selected).map_err(|e| format!("world.json / {e}"))?;
    let biome = index.min(map.biomes.len() - 1);
    let corner = cell(map.biomes[biome].site - xy(COVER) * 0.5 - v(0., 12.));
    let canvas = atlas::preview::render(&map, seed, corner, COVER, &Canvas::background(seed));
    fs::write(folder.join("cover.rgba"), canvas.image().bytes).map_err(|e| e.to_string())?;
    let catalog = entities::catalog();
    let reg = engine::materials::registry();
    let rows = Page::ALL
        .into_iter()
        .map(|page| match page {
            Page::World => map
                .biomes
                .iter()
                .map(|b| Asset {
                    label: b.name.clone(),
                    detail: b.id.clone(),
                    color: b.rim.unwrap_or(TEAL),
                })
                .collect(),
            Page::Materials => reg
                .materials()
                .iter()
                .map(|a| Asset {
                    label: a.name.clone(),
                    detail: format!("{:?}", a.phase),
                    color: a.color,
                })
                .collect(),
            Page::Creatures | Page::Animation => catalog
                .creatures
                .iter()
                .map(|c| Asset {
                    label: c.name.clone(),
                    detail: if page == Page::Animation {
                        format!("{:?}", c.skin)
                    } else {
                        format!("{} HP", c.health)
                    },
                    color: c.tint.unwrap_or(monsters::TISSUE_COLORS[c.skin as usize].1),
                })
                .collect(),
            Page::Props => catalog
                .prefabs
                .iter()
                .map(|p| Asset {
                    label: p.name.clone(),
                    detail: format!("{} x {}", p.blueprint.size().0, p.blueprint.size().1),
                    color: AMBER,
                })
                .collect(),
            Page::Abilities | Page::Events => {
                let entries = if page == Page::Abilities {
                    &catalog.rules.abilities
                } else {
                    &catalog.rules.events
                };
                entries
                    .iter()
                    .map(|e| Asset {
                        label: e.name.clone(),
                        detail: e.script.clone(),
                        color: if catalog.rules.director.contains(&e.script) {
                            AMBER
                        } else {
                            TEAL
                        },
                    })
                    .collect()
            }
        })
        .collect();
    let local = library::SOURCES
        .iter()
        .filter(|(name, _)| root.join(name).is_file())
        .count();
    Ok(Report {
        layout: map.layout,
        layouts,
        biome,
        rows,
        local,
    })
}
