//! Visual particle pack editor. The chamber runs an isolated, disposable world.
use super::{
    atlas::{cycle, step},
    inspector::*,
    *,
};
use engine::materials::Registry;
use serde_json::{json, Value};
use std::sync::Arc;
mod chamber;
mod draft;
mod fields;
use chamber::Chamber;
use draft::Draft;

#[derive(Clone, Copy)]
enum Pick {
    Partner,
    Near(usize),
    Into(usize),
    Thermal(&'static str),
    Decay,
}
enum Dialog {
    Pick(Pick),
    Text {
        title: &'static str,
        key: &'static str,
        value: String,
        limit: usize,
        replace: bool,
    },
    Close,
}
#[derive(Default)]
struct State {
    selected: usize,
    scroll: usize,
    tab: usize,
    channel: usize,
    rule: usize,
    b: String,
    drag: Option<f32>,
    dialog: Option<Dialog>,
    notice: String,
    exit: bool,
    remix: bool,
}
impl Inspector for State {
    fn drag(&mut self) -> &mut Option<f32> {
        &mut self.drag
    }
}
const ROWS: usize = 12;
impl State {
    fn a<'a>(&self, d: &'a Draft) -> &'a str {
        d.doc()["materials"][self.selected]["id"].as_str().unwrap()
    }
    fn select(&mut self, d: &Draft, index: usize) {
        let len = d.doc()["materials"].as_array().unwrap().len();
        self.selected = index.min(len - 1);
        self.scroll = self
            .scroll
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(ROWS))
            .min(len.saturating_sub(ROWS));
        if d.pack().get(&self.b).is_none() {
            self.b = "Water".into()
        }
        self.rule = 0;
        self.remix = true;
        self.notice.clear();
    }
    fn ask(&mut self, title: &'static str, key: &'static str, value: &str, limit: usize) {
        while get_char_pressed().is_some() {}
        self.dialog = Some(Dialog::Text {
            title,
            key,
            value: value.into(),
            limit,
            replace: true,
        })
    }
    fn create(&mut self, d: &Draft, template: &'static str) {
        let id = (1..)
            .map(|i| format!("Sample{i}"))
            .find(|id| d.pack().get(id).is_none())
            .unwrap();
        self.ask(
            "New stable ID (letters, digits, underscore)",
            template,
            &id,
            40,
        )
    }
    fn close(&mut self, d: &Draft) {
        if d.dirty() {
            self.dialog = Some(Dialog::Close)
        } else {
            self.exit = true
        }
    }
    fn header(&mut self, m: V, d: &mut Draft) -> Result<(), String> {
        logo(20., 20.);
        text("Material editor", 69., 16., 26, LIGHT);
        fit(
            &format!(
                "{} substances  /  {} contact rules",
                d.pack().materials().len(),
                d.doc()["reactions"].as_array().unwrap().len()
            ),
            Rect::new(290., 13., 326., 38.),
            17,
            DIM,
        );
        fit(
            if d.dirty() {
                "Unsaved edits"
            } else {
                "Asset pack"
            },
            Rect::new(635., 13., 176., 38.),
            16,
            if d.dirty() { AMBER } else { DIM },
        );
        for (i, s) in ["Undo", "Redo"].into_iter().enumerate() {
            let r = Rect::new(824. + i as f32 * 89., 13., 82., 38.);
            let can = d.can(i == 1);
            if face(r, false, m) && can {
                d.history(i == 1);
                self.select(d, self.selected);
            }
            fit(s, r, 17, if can { LIGHT } else { DIM });
        }
        if button(Rect::new(1002., 13., 148., 38.), "Save pack", true, m) {
            d.save()?;
            self.notice = "Saved materials.json. Restart Lab or Expedition to load the pack.".into()
        }
        if button(Rect::new(1158., 13., 102., 38.), "Close", false, m) {
            self.close(d)
        }
        panel(Rect::new(20., 63., 1240., 1.), LINE);
        Ok(())
    }
    fn list(&mut self, m: V, d: &Draft) {
        let area = Rect::new(20., 76., 246., 666.);
        frame(area);
        text("Materials", 33., 92., 20, LIGHT);
        let entries = d.doc()["materials"].as_array().unwrap();
        let n = entries.len();
        let delta = cycle(
            m,
            Rect::new(135., 86., 121., 32.),
            &format!("{}/{}", self.scroll + 1, n),
        );
        let wheel = if area.contains(m) {
            mouse_wheel().1
        } else {
            0.
        };
        self.scroll = (self.scroll as i32 + delta * ROWS as i32 - 3 * wheel.clamp(-1., 1.) as i32)
            .clamp(0, n.saturating_sub(ROWS) as i32) as usize;
        for (i, entry) in entries.iter().enumerate().skip(self.scroll).take(ROWS) {
            let y = 130. + (i - self.scroll) as f32 * 41.;
            let info = &d.pack().materials()
                [d.pack().get(entry["id"].as_str().unwrap()).unwrap() as usize];
            if face(Rect::new(32., y, 222., 37.), self.selected == i, m) {
                self.select(d, i)
            }
            panel(Rect::new(43., y + 10., 17., 17.), info.color);
            fit(&info.name, Rect::new(66., y, 130., 37.), 17, LIGHT);
            fit(
                entry["phase"].as_str().unwrap(),
                Rect::new(196., y, 55., 37.),
                14,
                DIM,
            );
        }
        text("Create material", 33., 641., 17, DIM);
        for (i, t) in ["liquid", "grain", "gas"].into_iter().enumerate() {
            if button(
                Rect::new(32. + i as f32 * 76., 674., 70., 42.),
                ["Liquid", "Grain", "Gas"][i],
                false,
                m,
            ) {
                self.create(d, t)
            }
        }
    }
    fn choose(&mut self, d: &mut Draft, pick: Pick, id: &str) -> Result<(), String> {
        let mut doc = d.doc().clone();
        let item = &mut doc["materials"][self.selected];
        match pick {
            Pick::Partner => {
                self.b = id.into();
                self.remix = true;
            }
            Pick::Near(i) => {
                doc["reactions"][i]["near"] = json!(id);
                if id != "$hot" {
                    self.b = id.into()
                }
            }
            Pick::Into(i) => doc["reactions"][i]["into"] = json!(id),
            Pick::Thermal(key) => {
                if id.is_empty() {
                    item.as_object_mut().unwrap().remove(key);
                } else {
                    let after = item[key]["after"].as_f64().unwrap_or(0.5);
                    item[key] = json!({"after":after,"into":id})
                }
            }
            Pick::Decay => {
                if id.is_empty() {
                    item.as_object_mut().unwrap().remove("decay");
                } else {
                    item["decay"] = json!(id)
                }
            }
        }
        d.edit(doc)
    }
    fn modal(&mut self, m: V, d: &mut Draft) -> Result<(), String> {
        draw_rectangle(0., 0., 1280., 800., color(DARK).with_alpha(0.87));
        frame(Rect::new(336., 283., 608., 218.));
        match self.dialog.as_mut().unwrap() {
            Dialog::Close => {
                text(
                    "Save material changes before closing?",
                    365.,
                    306.,
                    24,
                    LIGHT,
                );
                text("Discard leaves your files unchanged.", 365., 350., 18, DIM);
                if button(Rect::new(365., 409., 162., 41.), "Keep editing", false, m) {
                    self.dialog = None
                }
                if button(Rect::new(537., 409., 152., 41.), "Discard", false, m) {
                    self.exit = true
                }
                if button(Rect::new(699., 409., 216., 41.), "Save and close", true, m) {
                    d.save()?;
                    self.exit = true
                }
            }
            Dialog::Text {
                title,
                key,
                value,
                limit,
                replace,
            } => match edit_text(m, title, value, *limit, replace) {
                None => return Ok(()),
                Some(false) => self.dialog = None,
                Some(true) => {
                    let value = value.trim();
                    if matches!(*key, "copy" | "liquid" | "grain" | "gas") {
                        let index = d.create(key, self.selected, value)?;
                        self.select(d, index);
                        self.tab = 0;
                    } else {
                        let mut doc = d.doc().clone();
                        doc["materials"][self.selected][*key] = json!(value);
                        d.edit(doc)?;
                    }
                    self.dialog = None;
                }
            },
            Dialog::Pick(pick) => {
                let pick = *pick;
                frame(Rect::new(119., 63., 1042., 666.));
                let title = match pick {
                    Pick::Partner => "Choose sample B",
                    Pick::Near(_) => "Contact with",
                    Pick::Into(_) => "Reaction product",
                    Pick::Thermal(_) => "Thermal product",
                    Pick::Decay => "Expiry product",
                };
                text(title, 146., 89., 23, LIGHT);
                if button(Rect::new(1021., 82., 110., 38.), "Cancel", false, m) {
                    self.dialog = None
                }
                let extra = match pick {
                    Pick::Near(_) => Some(("$hot", "Any hot material")),
                    Pick::Thermal(_) => Some(("", "No transition")),
                    Pick::Decay => Some(("", "Air")),
                    _ => None,
                };
                let exclude = matches!(pick, Pick::Thermal(_) | Pick::Into(_)).then(|| self.a(d));
                let chosen = material_grid(m, d.pack(), extra, exclude);
                if let Some(id) = chosen {
                    self.choose(d, pick, &id)?;
                    self.dialog = None;
                }
            }
        }
        Ok(())
    }
    fn draw(&mut self, m: V, d: &mut Draft, chamber: &mut Chamber) -> Result<(), String> {
        let old = d.pack().clone();
        let modal = self.dialog.is_some();
        let mouse = if modal { V::splat(-100.) } else { m };
        self.header(mouse, d)?;
        self.list(mouse, d);
        self.fields(mouse, d)?;
        if self.remix || !Arc::ptr_eq(&old, d.pack()) {
            chamber.restart(d.pack().clone(), self.a(d), &self.b, false);
            self.remix = false;
        }
        chamber.draw(mouse, d, self.a(d), &self.b, &mut self.dialog);
        if modal {
            self.modal(m, d)?;
            if !Arc::ptr_eq(&old, d.pack()) {
                self.remix = true;
            }
        }
        Ok(())
    }
}

pub async fn run() {
    edit(&mut projects::Nav::default()).await
}
pub(super) async fn edit(nav: &mut projects::Nav) {
    prevent_quit();
    let mut state = State {
        b: "Water".into(),
        tab: 2,
        ..Default::default()
    };
    let mut draft = Draft::open(pack_dir()).map(|d| {
        let index = nav
            .focus
            .and_then(|i| d.pack().materials().get(i))
            .map_or("MoonDust", |a| a.id.as_str());
        let index = d.doc()["materials"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v["id"] == index)
            .unwrap_or(0);
        state.select(&d, index);
        state.scroll = index
            .saturating_sub(ROWS / 2)
            .min(d.pack().materials().len().saturating_sub(ROWS));
        let chamber = Chamber::new(d.pack().clone(), state.a(&d), &state.b);
        (d, chamber)
    });
    let mut frames = 0;
    loop {
        let m = nav.mouse();
        match &mut draft {
            Ok((d, chamber)) => {
                if nav.bar(
                    m,
                    state.dialog.is_some(),
                    &[("materials.json", d.doc())],
                    None,
                    None,
                ) || is_quit_requested()
                {
                    state.close(d)
                }
                if is_mouse_button_pressed(MouseButton::Left) {
                    state.notice.clear()
                }
                if let Err(e) = state.draw(m, d, chamber) {
                    state.notice = e
                }
                if state.exit {
                    break;
                }
                let hint = if state.notice.is_empty() {
                    "Select A on the left. Click B to change its material. Edits restart the mix. Save pack writes materials.json."
                } else {
                    &state.notice
                };
                fit(
                    hint,
                    Rect::new(20., 754., 1240., 36.),
                    17,
                    if state.notice.is_empty() { TEAL } else { AMBER },
                );
            }
            Err(e) => {
                text("Cannot open materials.json", 46., 54., 28, AMBER);
                fit(e, Rect::new(46., 114., 1180., 48.), 18, LIGHT);
                if button(Rect::new(46., 205., 160., 44.), "Close", false, m) || is_quit_requested()
                {
                    break;
                }
            }
        }
        frames += 1;
        if frames == 20 && arg("--capture") {
            capture_ui("material-editor");
            break;
        }
        next_frame().await;
    }
}
