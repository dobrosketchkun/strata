//! Mouse-driven ability and world-event authoring with an isolated Expedition range.
use super::{
    atlas::{cycle, step},
    inspector::*,
    *,
};
use crate::powers::Rules;
use serde_json::{json, Value};
mod book;
mod fields;
mod range;
use book::Book;
use fields::preset;
use range::Range;

const LISTS: [&str; 2] = ["abilities", "events"];
const ROWS: usize = 5;
enum Dialog {
    Close,
    Text {
        key: &'static str,
        value: String,
        replace: bool,
    },
    Material(bool),
}
#[derive(Default)]
struct State {
    role: usize,
    index: usize,
    effect: usize,
    scroll: usize,
    drag: Option<f32>,
    dialog: Option<Dialog>,
    notice: String,
    exit: bool,
}
impl Inspector for State {
    fn drag(&mut self) -> &mut Option<f32> {
        &mut self.drag
    }
}
impl State {
    fn select(&mut self, b: &Book, index: usize) {
        let n = b.doc[LISTS[self.role]].as_array().unwrap().len();
        self.index = index.min(n.saturating_sub(1));
        self.scroll = self
            .scroll
            .min(self.index)
            .max((self.index + 1).saturating_sub(ROWS))
            .min(n.saturating_sub(ROWS));
        self.effect = 0;
    }
    fn input(&mut self, key: &'static str, item: &Value) {
        while get_char_pressed().is_some() {}
        self.dialog = Some(Dialog::Text {
            key,
            value: item[key].as_str().unwrap().to_owned(),
            replace: true,
        })
    }
    fn close(&mut self, b: &Book) {
        if b.dirty() {
            self.dialog = Some(Dialog::Close)
        } else {
            self.exit = true
        }
    }
    fn header(&mut self, m: V, b: &mut Book) -> Result<(), String> {
        logo(20., 20.);
        text("Ability editor", 69., 16., 26, LIGHT);
        let old = self.role;
        tabs(
            m,
            Rect::new(261., 13., 349., 38.),
            &["Abilities", "World events"],
            &mut self.role,
        );
        if self.role != old {
            self.select(b, 0)
        }
        fit(
            if b.dirty() {
                "Unsaved edits"
            } else {
                "Asset pack"
            },
            Rect::new(629., 13., 174., 38.),
            16,
            if b.dirty() { AMBER } else { DIM },
        );
        for (i, s) in ["Undo", "Redo"].into_iter().enumerate() {
            let r = Rect::new(824. + i as f32 * 89., 13., 82., 38.);
            let can = b.can(i == 1);
            if face(r, false, m) && can {
                b.history(i == 1)?;
                self.select(b, self.index)
            }
            fit(s, r, 17, if can { LIGHT } else { DIM });
        }
        if button(Rect::new(1002., 13., 148., 38.), "Save pack", true, m) {
            b.save()?;
            self.notice =
                "Saved expedition.json. Restart Expedition and open Powers to use this pack.".into()
        }
        if button(Rect::new(1158., 13., 102., 38.), "Close", false, m) {
            self.close(b)
        }
        panel(Rect::new(20., 63., 1240., 1.), LINE);
        Ok(())
    }
    fn list(&mut self, m: V, b: &mut Book) -> Result<(), String> {
        let area = Rect::new(20., 76., 202., 666.);
        frame(area);
        let key = LISTS[self.role];
        let list = b.doc[key].as_array().unwrap();
        let n = list.len();
        let delta = cycle(m, Rect::new(32., 88., 178., 33.), &format!("{n} {key}"));
        let wheel = if area.contains(m) {
            mouse_wheel().1.clamp(-1., 1.) as i32
        } else {
            0
        };
        self.scroll = (self.scroll as i32 + delta * ROWS as i32 - wheel)
            .clamp(0, n.saturating_sub(ROWS) as i32) as usize;
        for (i, entry) in list.iter().enumerate().skip(self.scroll).take(ROWS) {
            let y = 134. + (i - self.scroll) as f32 * 44.;
            let r = Rect::new(32., y, 178., 39.);
            if face(r, i == self.index, m) {
                self.select(b, i)
            }
            panel(
                Rect::new(42., y + 15., 9., 9.),
                if entry["visual"].is_null() {
                    AMBER
                } else {
                    TEAL
                },
            );
            fit(
                entry["name"].as_str().unwrap(),
                Rect::new(55., y, 151., 39.),
                17,
                LIGHT,
            )
        }
        let new = button(Rect::new(32., 366., 86., 39.), "New", true, m);
        let can_copy = n > 0 && !list[self.index]["visual"].is_null();
        let copy = Rect::new(124., 366., 86., 39.);
        if (face(copy, false, m) && can_copy) || new {
            let index = b.add(key, (!new).then_some(self.index))?;
            self.select(b, index)
        }
        fit("Copy", copy, 17, if can_copy { LIGHT } else { DIM });
        panel(Rect::new(32., 422., 178., 1.), LINE);
        Ok(())
    }
    fn modal(&mut self, m: V, b: &mut Book, range: &mut Range) -> Result<(), String> {
        draw_rectangle(0., 0., 1280., 800., color(DARK).with_alpha(0.88));
        let list = LISTS[self.role];
        match self.dialog.as_mut().unwrap() {
            Dialog::Close => {
                frame(Rect::new(336., 283., 608., 218.));
                text(
                    "Save gameplay changes before closing?",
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
                    b.save()?;
                    self.exit = true
                }
            }
            Dialog::Text {
                key,
                value,
                replace,
            } => {
                frame(Rect::new(336., 283., 608., 218.));
                let (title, limit) = if *key == "name" {
                    ("Display name (22 characters)", 22)
                } else {
                    ("Field kit hint (90 characters)", 90)
                };
                if let Some(apply) = edit_text(m, title, value, limit, replace) {
                    if apply {
                        let mut doc = b.doc.clone();
                        doc[list][self.index][*key] = json!(value.trim());
                        b.edit(doc)?;
                    }
                    self.dialog = None;
                }
            }
            Dialog::Material(pool) => {
                frame(Rect::new(119., 63., 1042., 666.));
                text(
                    if *pool {
                        "Fill the test pool"
                    } else {
                        "Choose payload"
                    },
                    146.,
                    89.,
                    23,
                    LIGHT,
                );
                let reg = engine::materials::registry();
                if let Some(id) = material_grid(m, reg, None, None) {
                    if *pool {
                        range.pool = reg.get(&id).unwrap()
                    } else {
                        let mut doc = b.doc.clone();
                        doc[list][self.index]["visual"]["effects"][self.effect]["material"] =
                            json!(id);
                        b.edit(doc)?;
                    }
                    self.dialog = None;
                }
                if button(Rect::new(1021., 82., 110., 38.), "Cancel", false, m) {
                    self.dialog = None
                }
            }
        }
        Ok(())
    }
    fn draw(&mut self, m: V, b: &mut Book, range: &mut Range) -> Result<(), String> {
        let modal = self.dialog.is_some();
        let mouse = if modal { V::splat(-100.) } else { m };
        self.header(mouse, b)?;
        self.list(mouse, b)?;
        let list = LISTS[self.role];
        let mut doc = b.doc.clone();
        if let Some(item) = doc[list].get_mut(self.index) {
            let has_script = b.rules.director.contains(item["script"].as_str().unwrap());
            self.stack(mouse, item);
            self.effects(mouse, item, has_script);
            b.edit(doc)?;
        } else {
            frame(Rect::new(844., 76., 414., 666.));
            text("Click New to create an entry.", RIGHT, 102., 19, DIM);
        }
        range.draw(mouse, self, b)?;
        if modal {
            self.modal(m, b, range)?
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
        role: usize::from(nav.page() == Some(projects::Page::Events)),
        ..Default::default()
    };
    let mut session = Book::open(pack_dir()).and_then(|book| {
        if let Some(error) = PACK_WARNING.get() {
            return Err(error.clone());
        }
        let index = book.doc[LISTS[state.role]]
            .as_array()
            .unwrap()
            .iter()
            .position(|e| !e["visual"].is_null())
            .unwrap_or(0);
        state.select(&book, nav.focus.unwrap_or(index));
        let range = Range::new(&book, &state)?;
        Ok((book, range))
    });
    let mut frames = 0;
    loop {
        let m = nav.mouse();
        match &mut session {
            Ok((b, range)) => {
                let equip = b.doc[LISTS[state.role]][state.index]["script"]
                    .as_str()
                    .map(|id| (state.role == 1, id));
                if nav.bar(
                    m,
                    state.dialog.is_some(),
                    &[("expedition.json", &b.doc)],
                    None,
                    equip,
                ) || is_quit_requested()
                {
                    state.close(b)
                }
                if is_mouse_button_pressed(MouseButton::Left) {
                    state.notice.clear()
                }
                if let Err(e) = state.draw(m, b, range) {
                    state.notice = e
                }
                if state.exit {
                    break;
                }
                let hint = if state.notice.is_empty() {
                    "Teal entries use visual effects. Amber entries use Rhai. Changes reset the range. Save pack writes expedition.json."
                } else {
                    &state.notice
                };
                fit(
                    hint,
                    Rect::new(20., 754., 1240., 36.),
                    17,
                    if state.notice.is_empty() { TEAL } else { AMBER },
                )
            }
            Err(e) => {
                text("Cannot load the gameplay pack", 46., 54., 28, AMBER);
                fit(e, Rect::new(46., 114., 1180., 48.), 18, LIGHT);
                if button(Rect::new(46., 205., 160., 44.), "Close", false, m) || is_quit_requested()
                {
                    break;
                }
            }
        }
        frames += 1;
        if frames == 20 && arg("--capture") {
            capture_ui("ability-editor");
            break;
        }
        next_frame().await;
    }
}
