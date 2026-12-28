use super::*;
use crate::engine::blueprint::{Area, Blueprint};
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const SAMPLES: [(&str, usize, Cell, Cell); 4] = [
    ("Mill wheel", 17, (115, 61), (91, 91)),
    ("Steam beam", 18, (36, 35), (249, 65)),
    ("Watermill", 17, (0, 0), (320, 180)),
    ("Impact sluice", 19, (0, 0), (320, 180)),
];
const FOLDER: &str = "workshop";

fn save(dir: &Path, bp: &Blueprint) -> Result<PathBuf, String> {
    let data = bp.encode()?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    tmp.write_all(&data).map_err(|e| e.to_string())?;
    tmp.as_file().sync_all().map_err(|e| e.to_string())?;
    let prefix = if bp.is_scene() { "Scene" } else { "Part" };
    for i in 1..=9999 {
        let path = dir.join(format!("{prefix} {i:04}.json"));
        match tmp.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => tmp = e.file,
            Err(e) => return Err(e.error.to_string()),
        }
    }
    Err("Library full".into())
}

fn load(path: &Path) -> Result<Blueprint, String> {
    if fs::metadata(path).map_err(|e| e.to_string())?.len() > 24 * 1024 * 1024 {
        return Err("File exceeds 24 MB".into());
    }
    let data = fs::read(path).map_err(|e| e.to_string())?;
    let bp = Blueprint::decode(&data)?;
    if let Some(missing) = bp
        .scripts()
        .find(|n| !entities::catalog().scripts().contains(n))
    {
        return Err(format!(
            "Restore {missing} in behaviors.rhai to open this design"
        ));
    }
    Ok(bp)
}

#[derive(Default)]
struct Library {
    files: Vec<PathBuf>,
    index: usize,
}
impl Library {
    fn count(&self) -> usize {
        self.files.len() + SAMPLES.len() + entities::catalog().prefabs.len()
    }
    fn refresh(&mut self, focus: Option<&Path>) {
        let old = self.files.get(self.index).cloned();
        self.files = fs::read_dir(FOLDER)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        self.files.sort();
        self.index = self
            .files
            .iter()
            .position(|p| Some(p.as_path()) == focus.or(old.as_deref()))
            .unwrap_or(self.files.len());
    }
    fn name(&self) -> &str {
        self.files
            .get(self.index)
            .and_then(|p| p.file_stem()?.to_str())
            .unwrap_or_else(|| {
                let n = self.index - self.files.len();
                SAMPLES
                    .get(n)
                    .map(|s| s.0)
                    .unwrap_or_else(|| &entities::catalog().prefabs[n - SAMPLES.len()].name)
            })
    }
    fn read(&self) -> Result<Blueprint, String> {
        if let Some(path) = self.files.get(self.index) {
            return load(path);
        }
        let n = self.index - self.files.len();
        if n >= SAMPLES.len() {
            return Ok(entities::catalog().prefabs[n - SAMPLES.len()]
                .blueprint
                .clone());
        }
        let (_, id, origin, size) = SAMPLES[n];
        let w = scene(id);
        if size == w.size {
            // Full-width machines always overlap the miner in a centered view.
            // Mark the dry platform in each design so the move is visible and safe.
            let feet = match id {
                17 => (259, 46),
                19 => (238, 123),
                _ => return Err("Missing landing marker".into()),
            };
            return Ok(Blueprint::scene(&w, Some(feet))?);
        }
        Ok(Blueprint::capture(&w, Area { origin, size })?)
    }
    fn choose(&mut self, x: f32, y: f32, width: f32, m: V) -> bool {
        let count = self.count();
        let prev = button(Rect::new(x, y, 32., 32.), "<", false, m);
        let next = button(Rect::new(x + width - 32., y, 32., 32.), ">", false, m);
        if prev {
            self.index = (self.index + count - 1) % count
        }
        if next {
            self.index = (self.index + 1) % count
        }
        fit(
            self.name(),
            Rect::new(x + 33., y, width - 66., 32.),
            16,
            LIGHT,
        );
        prev || next
    }
}

struct Stamp {
    bp: Blueprint,
    texture: Texture2D,
    spawn_blocked: bool,
    source: Option<Area>,
}
impl Stamp {
    fn new(bp: Blueprint, source: Option<Area>) -> Self {
        let tank = bp.instantiate();
        let mut canvas = Canvas::new(tank.size);
        canvas.render(&tank, (0, 0), (0, 0), None);
        let texture = canvas.texture();
        Self {
            spawn_blocked: bp.spawn().is_some_and(|c| !spawn_clear(&tank, c)),
            bp,
            texture,
            source,
        }
    }
    fn rotate(&mut self) {
        self.bp.rotate();
        *self = Self::new(self.bp.clone(), self.source);
    }
    fn target(&self, mouse: V, offset: Cell, view: Cell) -> Area {
        let size = self.bp.size();
        let top = (mouse - xy(size) * 0.5)
            .round()
            .clamp(V::ZERO, (xy(view) - xy(size)).max(V::ZERO));
        Area {
            origin: cell(top + xy(offset)),
            size,
        }
    }
    fn preview(&self, area: Area, screen: V, scale: f32, ok: bool) {
        let dim = xy(area.size) * scale;
        draw_texture_ex(
            &self.texture,
            screen.x,
            screen.y,
            WHITE.with_alpha(0.84),
            DrawTextureParams {
                source: Some(Rect::new(0., 0., area.size.0 as f32, area.size.1 as f32)),
                dest_size: Some(dim),
                ..Default::default()
            },
        );
        outline(screen, dim, if ok { TEAL } else { 0xff655b });
        if let Some(feet) = self.bp.spawn() {
            marker(screen + xy(feet) * scale)
        }
    }
}
fn outline(p: V, dim: V, ink: u32) {
    draw_rectangle(p.x, p.y, dim.x, dim.y, color(ink).with_alpha(0.09));
    draw_rectangle_lines(p.x, p.y, dim.x, dim.y, 3., color(ink));
    for corner in [V::ZERO, dim, v(dim.x, 0.), v(0., dim.y)] {
        let at = p + corner;
        draw_rectangle(at.x - 2., at.y - 2., 5., 5., color(ink))
    }
}
fn marker(p: V) {
    draw_rectangle(p.x - 1., p.y - 22., 2., 22., color(AMBER));
    draw_rectangle(p.x, p.y - 22., 12., 8., color(AMBER));
    draw_rectangle(p.x - 5., p.y - 1., 11., 2., color(AMBER));
}

// A painted unsupported beam is already a body. Anchored wood must first be
// separated from its supports so we don't accidentally pin the whole building.
fn axle(w: &mut world::World, p: V) -> Result<&'static str, &'static str> {
    let (&h, b) = w
        .rigid
        .parts
        .iter()
        .find(|(h, b)| w.rigid.contains(**h, b, p))
        .ok_or("Click a loose timber or stone body. Cut its supports first.")?;
    if b.prop.and_then(props::Prop::chain).is_some() {
        return Err("Detach the chain before adding an axle");
    }
    let mut pose = w.rigid.pose(h);
    let c = cell(pose.local(p) + b.origin);
    let mut part = w.rigid.suspend(h);
    part.pivot = if part.pivot == Some(c) { None } else { Some(c) };
    let pinned = part.pivot.is_some();
    pose.vel = V::ZERO;
    pose.spin = 0.;
    w.rigid.resume(part, pose);
    Ok(if pinned {
        "Axle attached. Click its center to release."
    } else {
        "Axle released"
    })
}

fn body_bounds(w: &world::World, c: Cell) -> Option<Area> {
    let (&h, b) = w
        .rigid
        .parts
        .iter()
        .find(|(h, b)| w.rigid.contains(**h, b, center(c)))?;
    let pose = w.rigid.pose(h);
    let mut lo = xy(w.size);
    let mut hi = V::ZERO;
    for &pt in &b.cells {
        let q = pose.pos + pose.rotate(center(pt) - b.origin);
        lo = lo.min(q);
        hi = hi.max(q)
    }
    Some(Area::between(cell(lo), cell(hi)))
}

#[derive(Default, PartialEq, Copy, Clone)]
enum Mode {
    #[default]
    Select,
    Paint,
    Axle,
    Link,
    Script,
    Spawn,
    Stamp,
}
#[derive(Default)]
pub(super) struct Editor {
    pub open: bool,
    library: Library,
    mode: Mode,
    selection: Option<Area>,
    start: Option<Cell>,
    linking: Option<engine::ObjectId>,
    script_index: usize,
    spawn: Option<Cell>,
    stamp: Option<Stamp>,
    history: VecDeque<Blueprint>,
    design: Option<world::World>,
    message: String,
}
impl Editor {
    pub fn testing(&self) -> bool {
        self.design.is_some()
    }
    pub fn playtest(&mut self, w: &mut world::World) {
        match Blueprint::scene(w, self.spawn) {
            Ok(bp) => {
                self.design = Some(std::mem::replace(w, bp.instantiate()));
                self.toggle();
            }
            Err(e) => self.message = e.into(),
        }
    }
    pub fn return_to_edit(&mut self, w: &mut world::World) {
        if let Some(design) = self.design.take() {
            *w = design;
        }
        self.toggle();
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.mode(Mode::Select);
        self.selection = None;
        self.library.refresh(None);
    }
    pub fn reset(&mut self) {
        self.mode(Mode::Select);
        self.design = None;
        self.history.clear();
        self.spawn = None;
        self.selection = None;
    }
    fn mode(&mut self, mode: Mode) {
        self.start = None;
        self.linking = None;
        self.mode = mode;
        self.message.clear();
        if mode != Mode::Stamp {
            self.stamp = None
        }
    }
    pub fn brush(&mut self) {
        self.mode(Mode::Paint);
        self.selection = None;
    }
    pub fn painting(&self) -> bool {
        !self.open || self.mode == Mode::Paint
    }
    pub fn remember(&mut self, w: &world::World) {
        if let Ok(bp) = Blueprint::scene(w, self.spawn) {
            if self.history.len() >= 12 {
                self.history.pop_front();
            }
            self.history.push_back(bp);
        }
    }
    fn restore(&mut self, w: &mut world::World, bp: Blueprint) {
        *w = bp.instantiate();
        self.spawn = bp.spawn();
        self.selection = None;
        self.mode(Mode::Select);
    }
    pub fn hint(&self) -> String {
        if !self.message.is_empty() {
            return self.message.clone();
        }
        match self.mode {
            Mode::Select => {
                if let Some(a) = self.selection {
                    format!(
                        "{} × {} selected. Move, duplicate or save the selection as a part.",
                        a.size.0, a.size.1
                    )
                } else {
                    "Drag a rectangle or click a loose body. Pick a brush below to draw.".into()
                }
            }
            Mode::Paint => {
                "Draw with the selected brush. Wheel changes size. Select to capture a part.".into()
            }
            Mode::Script => "Choose a function and click a rigid part. Assigning it restarts its timer and state.".into(),
            Mode::Link => {
                if self.linking.is_some() {
                    "Click the pinned target. Click the switch again to disconnect.".into()
                } else {
                    "Click a moving part to use as a switch. A hard hit will release a linked axle."
                        .into()
                }
            }
            Mode::Axle => {
                "Click loose timber or stone to pin it. Click the axle again to release.".into()
            }
            Mode::Spawn => {
                "Click clear space to mark the miner’s feet. Click the flag again to clear it."
                    .into()
            }
            Mode::Stamp => {
                "Click to replace the outlined area, including air. Right click cancels.".into()
            }
        }
    }
    fn part(&self, w: &world::World) -> Result<Blueprint, String> {
        let bp = Blueprint::capture(w, self.selection.ok_or("Select a part first")?)?;
        if bp.is_empty() {
            return Err("Selection is empty".into());
        }
        Ok(bp)
    }
    fn save(&mut self, bp: Blueprint) -> Result<(), String> {
        let path = save(Path::new(FOLDER), &bp)?;
        self.library.refresh(Some(&path));
        self.message = format!("Saved {} in workshop", self.library.name());
        Ok(())
    }
    fn paste(&mut self, bp: Blueprint, source: Option<Area>) {
        self.mode(Mode::Stamp);
        self.stamp = Some(Stamp::new(bp, source));
    }

    pub fn panel(&mut self, w: &mut world::World, m: V) {
        if let Err(e) = self.controls(w, m) {
            self.message = e
        }
    }
    fn controls(&mut self, w: &mut world::World, m: V) -> Result<(), String> {
        frame(Rect::new(996., 327., 250., 378.));
        text("Workshop", 1010., 338., 21, LIGHT);
        if button(Rect::new(1162., 335., 72., 28.), "Undo", false, m) {
            let bp = self.history.pop_back().ok_or("No earlier edit")?;
            self.restore(w, bp);
            self.message = "Restored previous edit".into();
        }
        for (i, (name, mode)) in [
            ("Select", Mode::Select),
            ("Axle", Mode::Axle),
            ("Spawn", Mode::Spawn),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                Rect::new(1008. + i as f32 * 76., 372., 72., 32.),
                name,
                self.mode == mode,
                m,
            ) {
                self.mode(mode);
                self.selection = None;
            }
        }
        let pair = |i: usize, s: &str| {
            button(
                Rect::new(
                    1008. + (i % 2) as f32 * 115.,
                    411. + (i / 2) as f32 * 38.,
                    110.,
                    32.,
                ),
                s,
                false,
                m,
            )
        };
        if pair(0, "Move") {
            self.paste(self.part(w)?, self.selection)
        }
        if pair(1, "Duplicate") {
            self.paste(self.part(w)?, None)
        }
        if pair(2, "Rotate 90°") {
            if self.stamp.is_none() {
                self.paste(self.part(w)?, self.selection)
            }
            self.stamp.as_mut().unwrap().rotate();
        }
        if pair(3, "Delete") {
            let area = self.selection.ok_or("Select an area first")?;
            Blueprint::capture(w, area)?;
            self.remember(w);
            area.clear(w)?;
            self.selection = None;
            self.mode(Mode::Select);
        }
        if pair(4, "Save part") {
            self.save(self.part(w)?)?
        }
        if pair(5, "Save scene") {
            self.save(Blueprint::scene(w, self.spawn)?)?
        }
        panel(Rect::new(1009., 532., 223., 1.), LINE);
        if self.mode == Mode::Script {
            if button(Rect::new(1083., 613., 73., 34.), "Reload", false, m) {
                self.reload(w)?;
            }
            let programs = entities::catalog().scripts();
            let names = programs.names();
            text("Behavior", 1010., 543., 20, LIGHT);
            fit(
                &format!("{} / {}", self.script_index + 1, names.len() + 1),
                Rect::new(1155., 543., 78., 20.),
                15,
                TEAL,
            );
            let count = names.len() + 1;
            if button(Rect::new(1008., 573., 32., 32.), "<", false, m) {
                self.script_index = (self.script_index + count - 1) % count;
                self.message.clear();
            }
            if button(Rect::new(1201., 573., 32., 32.), ">", false, m) {
                self.script_index = (self.script_index + 1) % count;
                self.message.clear();
            }
            fit(
                names
                    .get(self.script_index)
                    .map_or("Detach", String::as_str),
                Rect::new(1041., 573., 159., 32.),
                16,
                TEAL,
            );
            if button(
                Rect::new(1008., 613., 70., 34.),
                "Detach",
                self.script_index == names.len(),
                m,
            ) {
                self.script_index = names.len();
                self.message = "Click a part to remove its behavior.".into();
            }
            if button(Rect::new(1161., 613., 72., 34.), "Library", false, m) {
                self.mode(Mode::Select);
            }
        } else {
            text("Library", 1010., 543., 20, LIGHT);
            let count = self.library.count();
            fit(
                &format!("{} / {count}", self.library.index + 1),
                Rect::new(1155., 543., 78., 20.),
                15,
                TEAL,
            );
            if self.library.choose(1008., 573., 225., m) {
                self.message.clear();
            }
            if button(Rect::new(1008., 613., 110., 34.), "Place", false, m) {
                let bp = self.library.read()?;
                if bp.size().0 > w.size.0 || bp.size().1 > w.size.1 {
                    return Err("Part does not fit the lab".into());
                }
                self.paste(bp, None);
            }
            if button(Rect::new(1123., 613., 110., 34.), "Load scene", false, m) {
                let bp = self.library.read()?;
                if !bp.is_scene() || bp.size() != w.size {
                    return Err("Choose a saved lab scene. Use Place for parts.".into());
                }
                self.remember(w);
                self.restore(w, bp);
                self.message = format!("Loaded {}", self.library.name());
            }
        }
        if button(
            Rect::new(1008., 655., 60., 35.),
            "Link",
            self.mode == Mode::Link,
            m,
        ) {
            self.mode(Mode::Link);
            self.selection = None;
        }
        if button(
            Rect::new(1073., 655., 68., 35.),
            "Script",
            self.mode == Mode::Script,
            m,
        ) {
            self.scripts();
        }
        if button(Rect::new(1146., 655., 87., 35.), "New scene", false, m) {
            self.remember(w);
            *w = scene(4);
            self.mode(Mode::Select);
            self.spawn = None;
            self.selection = None;
        }
        Ok(())
    }
    pub fn scripts(&mut self) {
        self.mode(Mode::Script);
        self.selection = None;
    }
    fn reload(&mut self, w: &mut world::World) -> Result<(), String> {
        let path = pack_dir().join("behaviors.rhai");
        let source = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let pack = entities::catalog();
        let current = pack.scripts().names().get(self.script_index).cloned();
        let live = w
            .rigid
            .parts
            .values()
            .filter_map(|b| b.script.as_ref().map(|s| s.name.as_str()));
        pack.reload(
            &source,
            live.chain(self.history.iter().flat_map(Blueprint::scripts)),
        )?;
        let programs = pack.scripts();
        self.script_index = programs
            .names()
            .iter()
            .position(|n| Some(n) == current.as_ref())
            .unwrap_or(0);
        for b in w.rigid.parts.values_mut() {
            if let Some(s) = &mut b.script {
                s.fault = None;
            }
        }
        self.message = format!(
            "Reloaded {} functions. Existing timers and state kept.",
            programs.names().len()
        );
        Ok(())
    }
    fn assign(&mut self, w: &mut world::World, p: V) -> Result<String, String> {
        let (&h, _) = w
            .rigid
            .parts
            .iter()
            .find(|(h, b)| w.rigid.contains(**h, b, p))
            .ok_or("Click a rigid body or prop")?;
        let programs = entities::catalog().scripts();
        let name = programs.names().get(self.script_index);
        let script = name.map(|n| engine::script::Instance::new(n)).transpose()?;
        self.remember(w);
        w.rigid.parts.get_mut(&h).unwrap().script = script;
        Ok(name.map_or_else(
            || "Behavior removed".into(),
            |n| format!("Assigned {n}. Click Test to run it."),
        ))
    }
    fn link(&mut self, w: &mut world::World, p: V) -> Result<&'static str, &'static str> {
        let hit = w
            .rigid
            .parts
            .iter()
            .find_map(|(&h, b)| w.rigid.contains(h, b, p).then_some(b.id()))
            .ok_or("Click a rigid body. Loose timber works.")?;
        let Some(source) = self.linking else {
            self.linking = Some(hit);
            return Ok("Click a pinned target. Click the switch again to disconnect.");
        };
        let h = w.rigid.handle(source).ok_or("Switch no longer exists")?;
        let target = if source == hit {
            None
        } else {
            if w.rigid.parts[&w.rigid.handle(hit).unwrap()].pivot.is_none() {
                return Err("Pick a body with an axle.");
            }
            Some(hit)
        };
        self.remember(w);
        w.rigid.parts.get_mut(&h).unwrap().target = target;
        self.linking = None;
        Ok(if target.is_some() {
            "Linked. Hit the striped switch to release the target axle."
        } else {
            "Disconnected."
        })
    }
    pub fn input(&mut self, w: &mut world::World, p: V) {
        if is_mouse_button_pressed(MouseButton::Right) && self.mode != Mode::Paint {
            self.mode(Mode::Select);
            return;
        }
        let c = cell(p.clamp(V::ZERO, xy(w.size) - V::ONE));
        if let Some(a) = self.start {
            self.selection = Some(Area::between(a, c));
            if !is_mouse_button_down(MouseButton::Left) {
                if a == c {
                    self.selection = body_bounds(w, c).or(self.selection)
                }
                self.start = None;
            }
        }
        if !is_mouse_button_pressed(MouseButton::Left) || !point_in(p, xy(w.size)) {
            return;
        }
        self.message.clear();
        match self.mode {
            Mode::Select => {
                self.start = Some(c);
                self.selection = Some(Area::between(c, c))
            }
            Mode::Paint => {}
            Mode::Script => self.message = self.assign(w, center(c)).unwrap_or_else(|s| s),
            Mode::Link => self.message = self.link(w, center(c)).unwrap_or_else(|e| e).into(),
            Mode::Axle => {
                if w.rigid.occupied(center(c)) {
                    self.remember(w);
                }
                self.message = axle(w, center(c)).unwrap_or_else(|s| s).into();
            }
            Mode::Spawn => {
                if self.spawn.is_some_and(|pt| xy(pt).distance(p) < 6.) {
                    self.remember(w);
                    self.spawn = None;
                } else if !spawn_clear(w, c) {
                    self.message = "Leave room for the miner above the flag".into()
                } else {
                    self.remember(w);
                    self.spawn = Some(c);
                }
            }
            Mode::Stamp => {
                let stamp = self.stamp.as_ref().unwrap();
                let dest = stamp.target(p, (0, 0), w.size);
                if let Err(e) = stamp.bp.check_placement(w, dest.origin, stamp.source) {
                    self.message = e.into();
                    return;
                }
                self.remember(w);
                let stamp = self.stamp.as_ref().unwrap();
                match stamp.bp.place(w, dest.origin, stamp.source) {
                    Err(e) => {
                        self.message = e.into();
                    }
                    Ok(()) => {
                        self.selection = Some(dest);
                        if stamp.source.is_some() {
                            self.mode(Mode::Select)
                        }
                    }
                }
            }
        }
    }
    pub fn draw(&self, w: &world::World, p: V, origin: V) {
        if self.mode == Mode::Script {
            for (&h, b) in &w.rigid.parts {
                if let Some(s) = &b.script {
                    let at = origin + w.rigid.pose(h).pos * 3.;
                    let tint = if s.fault.is_some() { AMBER } else { TEAL };
                    draw_circle_lines(at.x, at.y, 16., 2., color(tint));
                    let width = (s.name.len() as f32 * 8. + 16.).min(300.);
                    let r = Rect::new(
                        (at.x - width / 2.).clamp(origin.x, origin.x + 960. - width),
                        (at.y - 43.).max(origin.y),
                        width,
                        22.,
                    );
                    panel(r, DARK);
                    fit(&s.name, r, 14, tint);
                }
            }
        }
        if let Some(s) = self.linking.and_then(|id| w.pose(id)) {
            let a = origin + s.pos * 3.;
            draw_circle_lines(a.x, a.y, 15., 2., color(AMBER));
            if point_in(p, xy(w.size)) {
                let b = origin + p * 3.;
                draw_line(a.x, a.y, b.x, b.y, 2., color(AMBER))
            }
        }
        if let Some(a) = self.selection {
            outline(origin + xy(a.origin) * 3., xy(a.size) * 3., AMBER);
        }
        if let Some(c) = self.spawn {
            marker(origin + xy(c) * 3.)
        }
        if let Some(stamp) = &self.stamp {
            if stamp.bp.size().0 > w.size.0 || stamp.bp.size().1 > w.size.1 {
                fit(
                    "Too large for the lab. Rotate again.",
                    Rect::new(origin.x, origin.y + 8., 960., 30.),
                    18,
                    AMBER,
                );
                return;
            }
            if point_in(p, xy(w.size)) {
                let dest = stamp.target(p, (0, 0), w.size);
                let valid = stamp
                    .bp
                    .check_placement(w, dest.origin, stamp.source)
                    .is_ok();
                stamp.preview(dest, origin + xy(dest.origin) * 3., 3., valid)
            }
        }
    }
}

fn spawn_clear(w: &world::World, (x, y): Cell) -> bool {
    (x - 3..=x + 2)
        .all(|i| (y - 10..y).all(|j| w.at((i, j)) == AIR && !w.rigid.occupied(center((i, j)))))
}

// The field kit freezes the camera and simulation while stamps are being aimed.
#[derive(Default)]
pub(super) struct Field {
    pub open: bool,
    creatures: Option<super::spawner::Picker>,
    library: Library,
    stamp: Option<Stamp>,
    message: String,
}
fn overlaps(area: Area, center: V, half: V) -> bool {
    let d = center - xy(area.origin);
    (d + half).cmpgt(V::ZERO).all() && (d - half).cmplt(xy(area.size)).all()
}
fn check_field(g: &Mine, bp: &Blueprint, dst: Area) -> Result<(), &'static str> {
    if bp.spawn().is_none() && overlaps(dst, g.pos - g.origin - v(0., 5.), v(3., 5.)) {
        return Err("Move the outline away from the miner");
    }
    if g.wildlife
        .mobs
        .iter()
        .any(|m| m.hp > 0 && overlaps(dst, m.pos, m.kind.half()))
    {
        return Err("Move the outline away from creatures");
    }
    bp.check_placement(&g.world, dst.origin, None)
}
fn place_field(g: &mut Mine, bp: &Blueprint, dst: Area) -> Result<(), &'static str> {
    check_field(g, bp, dst)?;
    if let Some(c) = bp.spawn() {
        if !spawn_clear(&bp.instantiate(), c) {
            return Err("The spawn marker is blocked");
        }
    }
    bp.place(&mut g.world, dst.origin, None)?;
    if let Some(c) = bp.spawn() {
        g.pos = g.origin + xy(dst.origin) + xy(c);
        g.vel = V::ZERO;
        g.grounded = false;
    }
    Ok(())
}
impl Field {
    pub fn start(
        &mut self,
        g: &mut Mine,
        canvas: &mut Canvas,
        tex: &mut Texture2D,
        creatures: bool,
    ) {
        self.open = true;
        self.creatures = creatures.then(super::spawner::Picker::new);
        if creatures {
            return;
        }
        self.library.refresh(None);
        self.library.index = self.library.files.len() + SAMPLES.len();
        if arg("--scripts") {
            self.library.index += entities::catalog()
                .prefabs
                .iter()
                .position(|p| p.blueprint.scripts().next().is_some())
                .unwrap_or(0);
        }
        self.load();
        if g.zoom != Zoom::Wide {
            g.zoom = Zoom::Wide;
            *canvas = Canvas::new(g.zoom.size());
            *tex = canvas.texture();
        }
    }
    fn load(&mut self) {
        self.message.clear();
        self.stamp = match self.library.read() {
            Ok(bp) => Some(Stamp::new(bp, None)),
            Err(e) => {
                self.message = e;
                None
            }
        }
    }
    pub fn ui(&mut self, g: &mut Mine, m: V) {
        show_mouse(true);
        if let Some(picker) = &mut self.creatures {
            self.open = !picker.draw(g, m);
            return;
        }
        panel(Rect::new(0., 648., 1152., 68.), PANEL);
        logo(14., 667.);
        text("Prefabs", 63., 669., 21, LIGHT);
        if self.library.choose(155., 666., 234., m) {
            self.load()
        }
        if button(Rect::new(909., 662., 114., 40.), "Rotate 90°", false, m) {
            if let Some(stamp) = &mut self.stamp {
                stamp.rotate();
                self.message.clear()
            }
        }
        if button(Rect::new(1032., 662., 107., 40.), "Done", true, m)
            || is_mouse_button_pressed(MouseButton::Right)
            || is_key_pressed(KeyCode::Escape)
        {
            self.open = false;
            return;
        }
        let mut status = String::new();
        if let Some(stamp) = &self.stamp {
            let size = stamp.bp.size();
            let view = g.zoom.size();
            let offset = cell(g.viewport() - g.origin);
            let scale = g.zoom.scale() as f32;
            let dest = stamp.target(g.zoom.pixel(m), offset, view);
            if size.0 > view.0 || size.1 > view.1 {
                status = "Too large for this view. Try rotating.".into();
            } else if point_in(m, xy(DISPLAY)) {
                let valid = if stamp.spawn_blocked {
                    Err("The spawn marker is blocked")
                } else {
                    check_field(g, &stamp.bp, dest)
                };
                stamp.preview(
                    dest,
                    (xy(dest.origin) - xy(offset)) * scale,
                    scale,
                    valid.is_ok(),
                );
                if let Err(e) = valid {
                    status = e.into()
                } else if is_mouse_button_pressed(MouseButton::Left) {
                    self.message = match place_field(g, &stamp.bp, dest) {
                        Ok(()) => "Placed. Click elsewhere for another copy.".into(),
                        Err(e) => e.into(),
                    }
                }
            }
            let label = if stamp.bp.spawn().is_some() {
                "Moves miner to flag"
            } else {
                "Paused"
            };
            fit(
                &format!("{} × {}    /    {label}", size.0, size.1),
                Rect::new(396., 656., 506., 22.),
                16,
                TEAL,
            );
        }
        let info = if !status.is_empty() {
            &status
        } else if !self.message.is_empty() {
            &self.message
        } else {
            "Click to replace terrain and particles in the outline."
        };
        fit(
            info,
            Rect::new(396., 681., 506., 26.),
            16,
            if status.is_empty() { LIGHT } else { AMBER },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::fluid::LIMIT, mine::HOME, world::Tool};

    #[test]
    fn script_tool_attaches_detaches_and_preserves_history() {
        let mut w = scene(4);
        let p = v(50., 50.);
        engine::props::Prop::Crate.spawn(&mut w, p);
        let mut ed = Editor::default();
        ed.scripts();
        let programs = entities::catalog().scripts();
        let names = programs.names();
        assert!(ed.assign(&mut w, V::ZERO).is_err());
        ed.assign(&mut w, p).unwrap();
        let name = |w: &world::World| {
            w.rigid
                .parts
                .values()
                .find_map(|b| b.script.as_ref().map(|s| s.name.clone()))
        };
        assert_eq!(name(&w).as_ref(), names.first());
        ed.script_index = names.len();
        ed.assign(&mut w, p).unwrap();
        assert_eq!(name(&w), None);
        let before = ed.history.pop_back().unwrap();
        ed.restore(&mut w, before);
        assert_eq!(name(&w).as_ref(), names.first());
    }
    #[test]
    fn preview_returns_to_exact_design() {
        let mut w = scene(17);
        let start = w.p[0].p;
        let mut editor = Editor {
            open: true,
            ..Default::default()
        };
        editor.playtest(&mut w);
        assert!(editor.testing() && !editor.open);
        crate::checks::run(&mut w, 15);
        editor.return_to_edit(&mut w);
        assert!(editor.open && !editor.testing());
        assert_eq!(w.tick, 0);
        assert_eq!(w.p[0].p, start);
    }

    #[test]
    fn full_samples_fit_around_a_centered_miner() {
        for index in [2, 3] {
            let mut g = Mine::new(37);
            assert!(g.shift((HOME.0, -18)));
            g.pos = g.origin + v(360., 270.);
            g.camera = g.pos - v(0., 13.);
            let bp = Library {
                files: vec![],
                index,
            }
            .read()
            .unwrap();
            let dst = Area {
                origin: cell(g.viewport() - g.origin + v(32., 18.)),
                size: bp.size(),
            };
            assert!(dst.contains(g.pos - g.origin));
            place_field(&mut g, &bp, dst).unwrap();
            let feet = cell(g.pos - g.origin);
            assert!(spawn_clear(&g.world, feet));
            assert_ne!(g.world.at(feet), AIR);
        }
    }

    #[test]
    fn link_tool_and_streaming_preserve_the_switch() {
        let mut w = scene(19);
        let mut editor = Editor::default();
        let switch = v(253.5, 95.5);
        let hatch = v(95.5, 83.5);
        editor.link(&mut w, switch).unwrap();
        editor.link(&mut w, switch).unwrap();
        assert!(w.rigid.parts.values().all(|b| b.target.is_none()));
        editor.link(&mut w, switch).unwrap();
        assert!(editor.link(&mut w, v(253.5, 40.5)).is_err());
        editor.link(&mut w, hatch).unwrap();

        let bp = Blueprint::scene(&w, None).unwrap();
        let mut game = Mine::new(37);
        let home = (HOME.0, -18);
        assert!(game.shift(home));
        let a = Area {
            origin: (160, 160),
            size: w.size,
        };
        place_field(&mut game, &bp, a).unwrap();
        let src = game
            .world
            .rigid
            .parts
            .values()
            .find(|b| b.target.is_some())
            .unwrap();
        let source = src.id();
        let gate = src.target.unwrap();
        assert!(game.shift((90, -100)));
        assert!(game.world.pose(source).is_none());
        assert!(game.shift(home));
        let h = game.world.rigid.handle(source).unwrap();
        assert_eq!(game.world.rigid.parts[&h].target, Some(gate));
        let pos = game.world.pose(gate).unwrap().pos;
        for _ in 0..90 {
            gameplay::advance(&mut game.world, None)
        }
        assert!(game.world.pose(gate).unwrap().pos.y > pos.y + 10.);
    }

    #[test]
    fn library_samples_include_their_axles() {
        for index in 0..SAMPLES.len() {
            let bp = Library {
                files: vec![],
                index,
            }
            .read()
            .unwrap();
            let w = Blueprint::decode(&bp.encode().unwrap())
                .unwrap()
                .instantiate();
            assert_eq!(
                w.rigid.parts.values().filter(|p| p.pivot.is_some()).count(),
                if index == 3 { 2 } else { 1 }
            );
        }
    }

    #[test]
    fn scene_files_round_trip_and_never_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        for n in 1..=EXPERIMENTS.len() {
            let w = scene(n);
            let bp = Blueprint::scene(&w, Some((40, 30))).unwrap();
            let path = save(dir.path(), &bp).unwrap();
            let loaded = load(&path).unwrap();
            assert!(loaded.is_scene());
            assert_eq!(loaded.spawn(), Some((40, 30)));
            let mut restored = loaded.instantiate();
            assert_eq!(restored.params, w.params);
            assert_eq!(restored.cells, w.cells);
            assert_eq!(restored.p.len(), w.p.len());
            assert_eq!(restored.rigid.parts.len(), w.rigid.parts.len());
            for (a, b) in restored.p.iter().zip(&w.p) {
                assert_eq!(
                    (a.kind, a.p, a.vel, a.life, a.exposure, a.tag),
                    (b.kind, b.p, b.vel, b.life, b.exposure, b.tag)
                )
            }
            restored.advance(None);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), EXPERIMENTS.len());
        let data = Blueprint::scene(&scene(4), None).unwrap().encode().unwrap();
        let invalid = String::from_utf8(data)
            .unwrap()
            .replace("\"version\":1", "\"version\":2");
        assert!(Blueprint::decode(invalid.as_bytes()).is_err());
        assert!(Blueprint::decode(b"{").is_err());
    }

    #[test]
    fn moving_selection_rotation_and_undo() {
        let mut w = scene(4);
        w.rect(20, 20, 12, 4, WOOD);
        w.release();
        w.rebuild();
        axle(&mut w, v(24.5, 22.5)).unwrap();
        w.add(v(21., 27.), fluid::Kind::Water);
        w.p[0].vel = v(4., 3.);
        w.set((22, 29), ROCK);
        let src = Area::between((20, 20), (31, 29));
        let mut ed = Editor::default();
        ed.remember(&w);
        let mut bp = Blueprint::capture(&w, src).unwrap();
        bp.rotate();
        assert_eq!(bp.size(), (10, 12));
        bp.place(&mut w, (22, 22), Some(src)).unwrap();
        assert_eq!(w.at((22, 24)), ROCK);
        assert_eq!(w.p.len(), 1);
        assert_eq!(w.p[0].vel, v(-3., 4.));
        let (&h, b) = w.rigid.parts.iter().next().unwrap();
        let pose = w.rigid.pose(h);
        assert!(
            (pose.pos + pose.rotate(center(b.pivot.unwrap()) - b.origin)).distance(v(29.5, 26.5))
                < 0.01
        );
        let undo = ed.history.pop_back().unwrap();
        ed.restore(&mut w, undo);
        assert_eq!(w.at((22, 29)), ROCK);
        assert_eq!(w.p[0].vel, v(4., 3.));
        assert_eq!(w.rigid.parts.len(), 1);
        assert!(axle(&mut w, v(24.5, 22.5)).is_ok());
        assert!(w.rigid.parts.values().all(|b| b.pivot.is_none()));
    }

    #[test]
    fn rejected_pastes_leave_source_and_destination_intact() {
        let mut w = scene(17);
        let area = body_bounds(&w, (160, 106)).unwrap();
        assert!(Blueprint::capture(&w, Area::between((145, 90), (170, 120))).is_err());
        let bp = Blueprint::capture(&w, area).unwrap();
        let before = w.cells.clone();
        assert!(bp.place(&mut w, (300, 160), Some(area)).is_err());
        assert!(bp.place(&mut w, area.origin, None).is_err());
        assert_eq!(w.cells, before);
        assert_eq!(w.rigid.parts.len(), 1);
        let water = Blueprint::capture(&w, Area::between((25, 15), (30, 20))).unwrap();
        w.p.resize(LIMIT, w.p[0]);
        assert!(water.place(&mut w, (60, 70), None).is_err());
        assert_eq!(w.p.len(), LIMIT);
        assert_eq!(w.cells, before)
    }

    #[test]
    fn scene_moves_miner_only_with_a_valid_spawn() {
        let mut g = Mine::new(37);
        assert!(g.shift((HOME.0, -18)));
        let mut lab = scene(4);
        let at = (100, 100);
        let dst = Area {
            origin: at,
            size: lab.size,
        };
        lab.rect(80, 90, 25, 8, ROCK);
        let bp = Blueprint::scene(&lab, Some((90, 96))).unwrap();
        let initial = g.pos;
        assert!(place_field(&mut g, &bp, dst).is_err());
        assert_eq!(initial, g.pos);
        let bp = Blueprint::scene(&lab, Some((90, 90))).unwrap();
        place_field(&mut g, &bp, dst).unwrap();
        assert_eq!(g.pos, g.origin + v(190., 190.));
        assert_eq!(g.world.at((190, 190)), ROCK);
    }

    #[test]
    fn independent_wheels_survive_streaming_and_damage() {
        let mut lab = scene(17);
        crate::checks::run(&mut lab, 120);
        let a = body_bounds(&lab, (160, 106)).unwrap();
        let bp = Blueprint::capture(&lab, a).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let part = load(&save(dir.path(), &bp).unwrap()).unwrap();
        let mut g = Mine::new(37);
        // Fly into the air above Pine Ridge. Use actual streaming and collision caches.
        let base = (HOME.0, -18);
        assert!(g.shift(base));
        g.pos = g.origin + v(360., 270.);
        let blocked = Area {
            origin: (320, 225),
            size: a.size,
        };
        assert!(place_field(&mut g, &part, blocked).is_err());
        for x in [215, 410] {
            place_field(
                &mut g,
                &part,
                Area {
                    origin: (x, 185),
                    size: a.size,
                },
            )
            .unwrap();
        }
        let anchors = |g: &Mine| {
            let mut pins: Vec<_> = g
                .world
                .rigid
                .parts
                .iter()
                .filter_map(|(&h, b)| {
                    let s = g.world.rigid.pose(h);
                    Some(g.origin + s.pos + s.rotate(center(b.pivot?) - b.origin))
                })
                .collect();
            pins.sort_by(|a, b| a.x.total_cmp(&b.x));
            pins
        };
        let initial = anchors(&g);
        assert_eq!(initial.len(), 2);
        assert!(g.shift((base.0 + 1, base.1)));
        crate::checks::run(&mut g.world, 15);
        for (a, b) in anchors(&g).iter().zip(&initial) {
            assert!(a.distance(*b) < 0.15)
        }
        assert!(g.shift((90, -100)) && g.shift(base));
        let reloaded = anchors(&g);
        assert_eq!(reloaded.len(), 2);
        for (a, b) in reloaded.iter().zip(&initial) {
            assert!(a.distance(*b) < 0.15)
        }
        g.world.cut(initial[0] - g.origin, 4., Tool::Erase);
        crate::checks::run(&mut g.world, 20);
        let left = anchors(&g);
        assert_eq!(left.len(), 1);
        assert!(left[0].distance(initial[1]) < 0.15);
    }
}
