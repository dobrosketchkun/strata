//! Mouse-driven editor for Expedition's world pack.
use super::*;
use crate::worldgen::{
    editor::{keys, Draft},
    Brush,
};
use serde_json::{json, Value};
mod inspector;
mod paint;
pub(super) mod preview;
use preview::Preview;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Pan,
    Building,
    Creature,
    PickStart,
}
pub(super) enum TestAction {
    None,
    Step,
    End(EndRun),
}

/// The game viewport starts at y = 0. Keep the controls outside its input area.
pub(super) fn test_bar(g: &Mine, m: V, can_step: bool) -> TestAction {
    panel(Rect::new(0., -56., 1152., 56.), DARK);
    panel(Rect::new(0., -2., 1152., 2.), TEAL);
    logo(14., -44.);
    text("Playtest", 61., -41., 24, TEAL);
    fit(
        &format!(
            "{}    /    Seed {}    /    Tick {}",
            g.map.layout, g.seed, g.world.tick
        ),
        Rect::new(168., -48., 331., 38.),
        17,
        LIGHT,
    );
    fit(
        "Changes are temporary",
        Rect::new(502., -48., 220., 38.),
        16,
        DIM,
    );
    let step = Rect::new(735., -47., 99., 36.);
    if can_step {
        if button(step, "Step", false, m) {
            return TestAction::Step;
        }
    } else {
        panel(step, PANEL);
        fit("Step", step, 17, DIM);
    }
    if button(Rect::new(842., -47., 99., 36.), "Reset", false, m) {
        return TestAction::End(EndRun::ResetTest);
    }
    if button(Rect::new(949., -47., 188., 36.), "Back to editor", true, m) {
        return TestAction::End(EndRun::Exit);
    }
    TestAction::None
}
enum Dialog {
    Close,
    Layer(usize),
    Text {
        action: &'static str,
        value: String,
        replace: bool,
    },
}
struct Atlas {
    d: Draft,
    preview: Preview,
    paint: paint::Painter,
    painting: bool,
    picking: bool,
    start: Option<V>,
    mode: Mode,
    creature: usize,
    page: usize,
    tables: bool,
    table: usize,
    choice: usize,
    slider: Option<usize>,
    dialog: Option<Dialog>,
    notice: String,
    error: bool,
    exit: bool,
}
fn pigment(b: &Brush) -> u32 {
    b.fill.map_or_else(
        || match b.tile {
            ROCK => 0x77849d,
            WOOD => 0xcb8443,
            LAMP => 0xffcf52,
            WALL => 0x688add,
            ORE => 0xca6744,
            _ => 0x172d40,
        },
        |k| k.material().color,
    )
}
fn names() -> Vec<&'static str> {
    engine::materials::registry()
        .materials()
        .iter()
        .map(|m| m.id.as_str())
        .collect()
}
pub(super) fn cycle(m: V, r: Rect, label: &str) -> i32 {
    let prev = button(Rect::new(r.x, r.y, 32., r.h), "<", false, m);
    let next = button(Rect::new(r.right() - 32., r.y, 32., r.h), ">", false, m);
    fit(label, Rect::new(r.x + 33., r.y, r.w - 66., r.h), 17, LIGHT);
    next as i32 - prev as i32
}
pub(super) fn step(index: usize, delta: i32, n: usize) -> usize {
    (index as i32 + delta).rem_euclid(n.max(1) as i32) as usize
}
fn glyph(m: V, r: Rect, s: &str, active: bool) -> bool {
    let clicked = face(r, active, m);
    fit(s, r, 16, if active { TEAL } else { LIGHT });
    clicked
}
impl Atlas {
    fn new(d: Draft, seed: u32) -> Self {
        Self {
            preview: Preview::new(seed),
            painting: arg("--templates"),
            picking: false,
            start: arg("--playtest").then(|| d.selected().site),
            d,
            paint: Default::default(),
            mode: Mode::Pan,
            creature: 0,
            page: 0,
            tables: arg("--population"),
            table: 0,
            choice: 0,
            slider: None,
            dialog: None,
            notice: String::new(),
            error: false,
            exit: false,
        }
    }
    fn notify(&mut self, s: impl Into<String>, error: bool) {
        self.notice = s.into();
        self.error = error;
    }
    fn close(&mut self) {
        if self.d.dirty() {
            self.dialog = Some(Dialog::Close)
        } else {
            self.exit = true
        }
    }
    fn save(&mut self) -> Result<(), String> {
        self.d.save(self.preview.seed)?;
        self.notify(
            "Saved world.json. Restart Expedition to load the updated pack.",
            false,
        );
        Ok(())
    }
    fn ask(&mut self, action: &'static str, value: String) {
        self.dialog = Some(Dialog::Text {
            action,
            value,
            replace: true,
        });
        self.notice.clear();
    }
    fn modal(&mut self, m: V) -> Result<(), String> {
        draw_rectangle(0., 0., 1280., 800., color(DARK).with_alpha(0.85));
        frame(Rect::new(344., 283., 592., 218.));
        match self.dialog.as_mut() {
            Some(Dialog::Layer(index)) => {
                let source = &self.d.map.biomes[(self.d.selected().index as usize).max(2)].name;
                let unused: Vec<_> = keys(&self.d.doc()["biomes"])
                    .into_iter()
                    .filter(|k| !self.d.map.biomes.iter().any(|b| &b.id == k))
                    .collect();
                text("Add a layer", 373., 305., 24, LIGHT);
                if unused.is_empty() {
                    text("All biomes are in this layout.", 373., 358., 17, DIM);
                } else {
                    *index = step(
                        *index,
                        cycle(m, Rect::new(373., 347., 323., 38.), &unused[*index]),
                        unused.len(),
                    );
                    if button(Rect::new(708., 347., 199., 38.), "Use existing", false, m) {
                        self.d.insert_biome(&unused[*index])?;
                        self.page = self.d.selected().index as usize / 5;
                        self.dialog = None;
                        return Ok(());
                    }
                }
                if button(Rect::new(373., 408., 143., 40.), "Cancel", false, m) {
                    self.dialog = None;
                } else if button(
                    Rect::new(528., 408., 379., 40.),
                    &format!("Create from {source}"),
                    true,
                    m,
                ) {
                    self.ask(
                        "biomes",
                        format!("Layer{}", keys(&self.d.doc()["biomes"]).len() + 1),
                    );
                }
            }
            Some(Dialog::Close) => {
                text("Save changes before closing?", 373., 309., 25, LIGHT);
                text(
                    "Discard leaves the file on disk unchanged.",
                    373.,
                    357.,
                    17,
                    DIM,
                );
                if button(Rect::new(373., 421., 154., 42.), "Keep editing", false, m) {
                    self.dialog = None
                }
                if button(Rect::new(535., 421., 148., 42.), "Discard", false, m) {
                    self.exit = true
                }
                if button(Rect::new(691., 421., 216., 42.), "Save and close", true, m) {
                    self.dialog = None;
                    self.save()?;
                    self.exit = true;
                }
            }
            Some(Dialog::Text {
                action,
                value,
                replace,
            }) => {
                let title = match *action {
                    "seed" => "Preview seed",
                    "layouts" => "Copy layout   /   shared biome definitions",
                    "biomes" => "Duplicate layer as a new biome",
                    "name" => "Biome display name",
                    "guide" => "Field kit description",
                    "rock" => "Rock color   /   six hex digits",
                    "rim" => "Rim color   /   six hex digits",
                    "duplicate" => "Copy structure",
                    _ => "New structure",
                };
                text(title, 373., 306., 23, LIGHT);
                let back = button(Rect::new(849., 350., 58., 42.), "Del", false, m);
                if back || is_key_pressed(KeyCode::Backspace) {
                    value.pop();
                    *replace = false;
                }
                while let Some(ch) = get_char_pressed() {
                    if !ch.is_control() {
                        if *replace {
                            value.clear();
                            *replace = false
                        }
                        if value.chars().count() < 90 {
                            value.push(ch)
                        }
                    }
                }
                let field = Rect::new(373., 350., 468., 42.);
                frame(field);
                fit(value, field, 20, if *replace { TEAL } else { LIGHT });
                text("Type to replace the suggestion", 373., 416., 16, DIM);
                let apply = button(Rect::new(782., 409., 125., 40.), "Apply", true, m)
                    || is_key_pressed(KeyCode::Enter);
                if apply {
                    let val = value.trim().to_owned();
                    match *action {
                        "seed" => {
                            self.preview.seed = val
                                .parse::<u32>()
                                .map_err(|_| "Use an integer between 0 and 4294967295")?
                        }
                        key @ ("rock" | "rim") if val.is_empty() => self.d.change(|doc, s| {
                            doc["biomes"][&s.biome].as_object_mut().unwrap().remove(key);
                        })?,
                        key @ ("name" | "guide" | "rock" | "rim") => self
                            .d
                            .change(|doc, s| doc["biomes"][&s.biome][key] = json!(val))?,
                        "duplicate" => self.d.create("structures", &val, true)?,
                        group => self.d.create(group, &val, false)?,
                    }
                    self.page = (self.d.selected().index as usize) / 5;
                    self.dialog = None;
                    self.notice.clear();
                } else if button(Rect::new(667., 409., 106., 40.), "Cancel", false, m) {
                    self.dialog = None;
                    self.notice.clear();
                }
            }
            None => {}
        }
        if self.error && self.dialog.is_some() {
            fit(&self.notice, Rect::new(357., 461., 566., 29.), 16, AMBER);
        }
        Ok(())
    }
    fn header(&mut self, m: V) -> Result<(), String> {
        logo(20., 20.);
        text("World editor", 69., 16., 26, LIGHT);
        let delta = cycle(m, Rect::new(242., 13., 199., 38.), &self.d.sel().layout);
        if delta != 0 {
            let list = keys(&self.d.doc()["layouts"]);
            let i = list.iter().position(|k| k == &self.d.sel().layout).unwrap();
            self.d.select_layout(&list[step(i, delta, list.len())])?;
            self.page = 0;
        }
        if glyph(m, Rect::new(449., 13., 85., 38.), "Copy", false) {
            self.ask(
                "layouts",
                format!("World{}", keys(&self.d.doc()["layouts"]).len() + 1),
            )
        }
        let primary = self.d.doc()["default"] == self.d.sel().layout;
        if glyph(
            m,
            Rect::new(542., 13., 130., 38.),
            if primary {
                "Default world"
            } else {
                "Set default"
            },
            primary,
        ) {
            self.d.change(|doc, s| doc["default"] = json!(s.layout))?;
        }
        let play = Rect::new(686., 13., 150., 38.);
        if face(play, true, m) {
            self.start = Some(self.d.selected().site);
        }
        draw_triangle(v(710., 24.), v(710., 40.), v(723., 32.), color(TEAL));
        fit("Playtest", Rect::new(724., 13., 99., 38.), 18, TEAL);
        for (i, (label, active)) in [("Undo", self.d.can_undo()), ("Redo", self.d.can_redo())]
            .into_iter()
            .enumerate()
        {
            let r = Rect::new(850. + i as f32 * 85., 13., 78., 38.);
            if face(r, false, m) && active {
                self.d.history(i == 1)?;
                self.page = self.d.selected().index as usize / 5;
            }
            fit(label, r, 16, if active { LIGHT } else { DIM });
        }
        let save = Rect::new(1020., 13., 136., 38.);
        let pressed = face(save, false, m);
        fit("Save world", save, 17, LIGHT);
        if self.d.dirty() {
            draw_circle(1141., 32., 4., color(AMBER));
        }
        if pressed {
            self.save()?
        }
        if button(Rect::new(1164., 13., 96., 38.), "Close", false, m) {
            self.close()
        }
        panel(Rect::new(20., 63., 1240., 1.), LINE);
        Ok(())
    }
    fn overview(&mut self, m: V) -> Result<(), String> {
        frame(Rect::new(20., 76., 888., 578.));
        fit(
            &self.d.selected().name,
            Rect::new(28., 80., 201., 41.),
            21,
            LIGHT,
        );
        let r = Rect::new(271., 85., 130., 32.);
        if glyph(m, r, &format!("Seed {}", self.preview.seed), false) {
            self.ask("seed", self.preview.seed.to_string())
        }
        if button(Rect::new(236., 85., 30., 32.), "<", false, m) {
            self.preview.seed = self.preview.seed.wrapping_sub(1)
        }
        if button(Rect::new(406., 85., 30., 32.), ">", false, m) {
            self.preview.seed = self.preview.seed.wrapping_add(1)
        }
        if glyph(m, Rect::new(469., 85., 77., 32.), "Grid", self.preview.grid) {
            self.preview.grid = !self.preview.grid
        }
        if glyph(
            m,
            Rect::new(552., 85., 88., 32.),
            "Markers",
            self.preview.marks,
        ) {
            self.preview.marks = !self.preview.marks
        }
        if glyph(m, Rect::new(646., 85., 103., 32.), "Recenter", false) {
            self.preview.home(&self.d)
        }
        if button(Rect::new(772., 85., 36., 32.), "-", false, m) {
            self.preview.scale = (self.preview.scale - 1).max(1)
        }
        fit(
            &format!("{}x", self.preview.scale),
            Rect::new(808., 85., 52., 32.),
            17,
            TEAL,
        );
        if button(Rect::new(860., 85., 36., 32.), "+", false, m) {
            self.preview.scale = (self.preview.scale + 1).min(4)
        }
        let c = entities::catalog();
        let active = if self.picking {
            Mode::PickStart
        } else {
            self.mode
        };
        if let Some(p) =
            self.preview
                .draw(&mut self.d, m, active, &c.creatures[self.creature].id)?
        {
            self.start = Some(p);
        }
        frame(Rect::new(20., 666., 888., 86.));
        for (i, (label, mode)) in [
            ("Pan", Mode::Pan),
            ("Structure", Mode::Building),
            ("Creature", Mode::Creature),
        ]
        .into_iter()
        .enumerate()
        {
            if glyph(
                m,
                Rect::new(32. + i as f32 * 111., 678., 105., 36.),
                label,
                mode == active,
            ) {
                self.mode = mode;
                self.picking = false;
                self.notice.clear();
            }
        }
        if self.mode == Mode::Creature {
            let delta = cycle(
                m,
                Rect::new(407., 678., 310., 36.),
                &c.creatures[self.creature].name,
            );
            self.creature = step(self.creature, delta, c.creatures.len());
        } else {
            self.templates(m, Rect::new(407., 678., 310., 36.));
        }
        if button(Rect::new(733., 678., 161., 36.), "Paint templates", true, m) {
            self.painting = true;
            self.picking = false;
            self.notice.clear();
        }
        text(
            match active {
                Mode::PickStart => {
                    "Click open space to play here. The outline shows the miner's clearance."
                }
                Mode::Pan => {
                    "Drag the map to explore. Scroll to zoom. The flag marks the arrival point."
                }
                Mode::Building => {
                    "Click to place a fixed structure. Right-click a gold marker to remove it."
                }
                Mode::Creature => {
                    "Click to place a fixed encounter. Right-click a pink marker to remove it."
                }
            },
            34.,
            723.,
            16,
            DIM,
        );
        if button(
            Rect::new(20., 759., 144., 34.),
            if self.picking {
                "Cancel start"
            } else {
                "Pick start"
            },
            self.picking,
            m,
        ) {
            self.picking = !self.picking;
            self.notice.clear();
        }
        self.inspector(m)
    }
    fn templates(&mut self, m: V, r: Rect) {
        let list = keys(&self.d.doc()["structures"]);
        let name = &self.d.sel().stamp;
        let delta = cycle(m, r, if name.is_empty() { "No template" } else { name });
        if delta != 0 && !list.is_empty() {
            let i = list.iter().position(|s| s == name).unwrap_or_default();
            self.d
                .select_stamp(list[step(i, delta, list.len())].clone());
        }
    }
    fn frame(&mut self, m: V) -> Result<(), String> {
        let modal = self.dialog.is_some();
        let mouse = if modal { V::splat(-100.) } else { m };
        let rev = self.d.revision;
        self.header(mouse)?;
        if self.painting {
            self.painter(mouse)?
        } else {
            self.overview(mouse)?
        }
        if self.d.revision != rev {
            self.notice.clear();
        }
        if modal {
            self.modal(m)?
        }
        Ok(())
    }
}
pub async fn run(seed: u32) {
    edit(seed, &mut projects::Nav::default()).await
}
pub(super) async fn edit(seed: u32, nav: &mut projects::Nav) {
    prevent_quit();
    let choice = std::env::args().skip_while(|s| s != "--world").nth(1);
    let mut editor = Draft::open(&pack_dir(), nav.layout().or(choice.as_deref())).map(|mut d| {
        if let Some(i) = nav.focus.filter(|i| *i < d.map.biomes.len()) {
            d.select_biome(i)
        }
        let mut a = Atlas::new(d, seed);
        a.page = a.d.selected().index as usize / 5;
        a
    });
    let mut frames = 0;
    loop {
        let m = nav.mouse();
        match &mut editor {
            Err(e) => {
                text("Cannot open world.json", 48., 60., 27, AMBER);
                fit(e, Rect::new(48., 114., 1164., 60.), 20, LIGHT);
                if button(Rect::new(48., 220., 150., 44.), "Close", false, m) || is_quit_requested()
                {
                    break;
                }
            }
            Ok(a) => {
                if nav.bar(
                    m,
                    a.dialog.is_some(),
                    &[("world.json", a.d.doc())],
                    Some((
                        a.preview.seed,
                        &a.d.sel().layout,
                        a.d.selected().index as usize,
                    )),
                    None,
                ) || is_quit_requested()
                {
                    a.close()
                }
                if let Err(e) = a.frame(m) {
                    a.notify(e, true)
                }
                if a.exit {
                    break;
                }
                if a.dialog.is_none() {
                    let hint = if a.notice.is_empty() {
                        if a.painting {
                            "Templates are shared by all layouts that use them."
                        } else {
                            "Playtest starts at the flag. Use Pick start to try a different spot."
                        }
                    } else {
                        &a.notice
                    };
                    fit(
                        hint,
                        Rect::new(176., 759., 928., 34.),
                        17,
                        if a.error && !a.notice.is_empty() {
                            AMBER
                        } else {
                            TEAL
                        },
                    );
                    if a.d.dirty() {
                        fit(
                            "Unsaved edits",
                            Rect::new(1110., 759., 150., 34.),
                            17,
                            AMBER,
                        );
                    }
                }
                if let Some(start) = a.start.take() {
                    loop {
                        let game = match Mine::playtest(a.preview.seed, a.d.map.clone(), start) {
                            Ok(g) => g,
                            Err(e) => {
                                a.notify(e, true);
                                break;
                            }
                        };
                        a.picking = false;
                        // Consume the launch/reset click before the game sees input.
                        next_frame().await;
                        let end = play(game, progress::Progress::playtest(start), false).await;
                        show_mouse(true);
                        if matches!(end, EndRun::Exit) {
                            if arg("--capture") {
                                return;
                            }
                            a.notify("Playtest stopped. Your draft is unchanged.", false);
                            break;
                        }
                    }
                }
            }
        }
        frames += 1;
        if frames == 12 && arg("--capture") {
            capture_ui("world-editor");
            break;
        }
        next_frame().await;
    }
}
