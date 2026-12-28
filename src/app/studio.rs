//! Visual entity pack authoring. The active gameplay catalog remains immutable.
use super::atlas::{cycle, step};
use super::*;
use crate::{
    monsters::{Monster, Motion, Species, Wildlife},
    world::World,
};
use serde_json::{json, Value};
mod actors;
mod animation;
mod pack;
mod props;
mod trial;
use pack::Pack;
use trial::Trial;

const TABS: [&str; 3] = ["Creatures", "Animation", "Props"];
const RIGHT: f32 = 856.;
const WIDTH: f32 = 388.;
const BOARD: Rect = Rect::new(280., 76., 546., 666.);
fn materials() -> Vec<String> {
    engine::materials::registry()
        .materials()
        .iter()
        .map(|m| m.id.clone())
        .collect()
}
fn name(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn int(v: &Value) -> i32 {
    v.as_i64().unwrap_or(0) as i32
}
fn pair(v: &Value) -> Cell {
    (int(&v[0]), int(&v[1]))
}
fn pick(m: V, r: Rect, current: &str, choices: &[String]) -> Option<String> {
    let delta = cycle(m, r, if current.is_empty() { "None" } else { current });
    if delta == 0 || choices.is_empty() {
        return None;
    }
    let index = choices.iter().position(|s| s == current).unwrap_or(0);
    Some(choices[step(index, delta, choices.len())].clone())
}
fn option(m: V, y: f32, label: &str, current: &str, choices: &[String]) -> Option<String> {
    text(label, RIGHT, y + 7., 17, DIM);
    pick(
        m,
        Rect::new(RIGHT + 124., y, WIDTH - 124., 33.),
        current,
        choices,
    )
}
fn toggle(m: V, y: f32, label: &str, v: &mut Value, k: &str) {
    let on = v[k] == true;
    text(label, RIGHT, y + 7., 17, DIM);
    if button(
        Rect::new(RIGHT + 124., y, WIDTH - 124., 32.),
        if on { "On" } else { "Off" },
        on,
        m,
    ) {
        v[k] = json!(!on)
    }
}
fn tabs(m: V, r: Rect, labels: &[&str], active: &mut usize) {
    let w = (r.w + 6.) / labels.len() as f32;
    for (i, s) in labels.iter().enumerate() {
        if button(
            Rect::new(r.x + i as f32 * w, r.y, w - 6., r.h),
            s,
            *active == i,
            m,
        ) {
            *active = i
        }
    }
}
fn paint_grid(r: Rect, s: f32) {
    if s < 5. {
        return;
    }
    let c = color(0x8da9bf).with_alpha(0.14);
    for i in 0..=(r.w / s) as usize {
        let x = r.x + i as f32 * s;
        draw_line(x, r.y, x, r.bottom(), 1., c);
    }
    for j in 0..=(r.h / s) as usize {
        let y = r.y + j as f32 * s;
        draw_line(r.x, y, r.right(), y, 1., c);
    }
}
fn board(area: Rect, size: Cell, max: f32) -> (Rect, f32) {
    let s = (area.w / size.0 as f32)
        .min(area.h / size.1 as f32)
        .floor()
        .min(max)
        .max(1.);
    let p = (area.center() - xy(size) * s * 0.5).floor();
    (Rect::new(p.x, p.y, size.0 as f32 * s, size.1 as f32 * s), s)
}

enum Dialog {
    Text {
        title: &'static str,
        path: String,
        value: String,
        replace: bool,
    },
    Close,
}
#[derive(Default)]
struct State {
    tab: usize,
    actor: usize,
    plan: usize,
    sheet: usize,
    motion: usize,
    frame: usize,
    play: bool,
    brush: usize,
    plane: usize,
    paint: Option<animation::Stroke>,
    prop: props::Tools,
    trial: Option<Trial>,
    drag: Option<f32>,
    dialog: Option<Dialog>,
    notice: String,
    error: bool,
    exit: bool,
}
impl State {
    fn reset(&mut self) {
        self.trial = None;
        self.drag = None;
        self.paint = None;
        self.frame = 0;
        self.prop = Default::default();
        self.notice.clear();
        self.error = false;
    }
    fn ask(&mut self, title: &'static str, path: String, value: &str) {
        self.dialog = Some(Dialog::Text {
            title,
            path,
            value: value.into(),
            replace: true,
        });
    }
    fn notify(&mut self, e: String) {
        self.error = true;
        self.notice = e;
    }
    fn save(&mut self, p: &mut Pack) -> Result<(), String> {
        p.save()?;
        self.notice = "Saved. Restart the game or Lab to load these changes.".into();
        self.error = false;
        Ok(())
    }
    fn close(&mut self, p: &Pack) {
        if p.dirty() {
            self.dialog = Some(Dialog::Close)
        } else {
            self.exit = true
        }
    }
    fn modal(&mut self, m: V, p: &mut Pack) -> Result<(), String> {
        draw_rectangle(0., 0., 1280., 800., color(DARK).with_alpha(0.85));
        frame(Rect::new(336., 283., 608., 218.));
        match self.dialog.as_mut() {
            Some(Dialog::Close) => {
                text("Save entity changes before closing?", 365., 306., 24, LIGHT);
                text("Discard leaves your files unchanged.", 365., 350., 18, DIM);
                if button(Rect::new(365., 409., 162., 41.), "Keep editing", false, m) {
                    self.dialog = None
                }
                if button(Rect::new(537., 409., 152., 41.), "Discard", false, m) {
                    self.exit = true
                }
                if button(Rect::new(699., 409., 216., 41.), "Save and close", true, m) {
                    self.save(p)?;
                    self.exit = true
                }
            }
            Some(Dialog::Text {
                title,
                path,
                value,
                replace,
            }) => {
                text(title, 365., 306., 23, LIGHT);
                if button(Rect::new(850., 351., 65., 40.), "Del", false, m)
                    || is_key_pressed(KeyCode::Backspace)
                {
                    value.pop();
                    *replace = false
                }
                while let Some(ch) = get_char_pressed() {
                    if ch.is_control() {
                        continue;
                    }
                    if *replace {
                        value.clear();
                        *replace = false
                    }
                    if value.chars().count() < 40 {
                        value.push(ch)
                    }
                }
                let r = Rect::new(365., 351., 474., 40.);
                frame(r);
                fit(value, r, 20, if *replace { TEAL } else { LIGHT });
                text("Type to replace the value", 365., 418., 16, DIM);
                if button(Rect::new(679., 409., 110., 41.), "Cancel", false, m) {
                    self.dialog = None
                } else if button(Rect::new(799., 409., 116., 41.), "Apply", true, m)
                    || is_key_pressed(KeyCode::Enter)
                {
                    let mut doc = p.docs[self.tab].clone();
                    let value = value.trim();
                    if path.ends_with("/tint") && value.is_empty() {
                        doc["creatures"][self.actor]
                            .as_object_mut()
                            .unwrap()
                            .remove("tint");
                    } else if path.ends_with("/tint") {
                        doc["creatures"][self.actor]["tint"] = json!(value);
                    } else {
                        *doc.pointer_mut(path).ok_or("Missing field")? = json!(value);
                    }
                    p.edit(self.tab, doc)?;
                    self.dialog = None;
                    self.trial = None;
                    self.notice.clear();
                }
            }
            None => {}
        }
        Ok(())
    }
    // Sliders preview continuously. Compile and record one edit on release.
    fn number(
        &mut self,
        m: V,
        y: f32,
        label: &str,
        current: f64,
        (lo, hi, unit): (f64, f64, f64),
    ) -> Option<Value> {
        text(label, RIGHT, y + 8., 17, DIM);
        let mut value = current;
        let x = RIGHT + 157.;
        let area = Rect::new(x - 5., y, 134., 33.);
        let mut commit = false;
        if area.contains(m) && is_mouse_button_pressed(MouseButton::Left) {
            self.drag = Some(y)
        }
        if self.drag == Some(y) && m.x >= 0. {
            value = lo + (hi - lo) * ((m.x - x) as f64 / 124.).clamp(0., 1.);
            if !is_mouse_button_down(MouseButton::Left) {
                self.drag = None;
                commit = true;
            }
        }
        if button(Rect::new(RIGHT + 117., y, 29., 32.), "-", false, m) {
            value -= unit;
            commit = true
        }
        if button(Rect::new(RIGHT + 359., y, 29., 32.), "+", false, m) {
            value += unit;
            commit = true
        }
        value = ((value / unit).round() * unit).clamp(lo, hi);
        let amount = ((value - lo) / (hi - lo)).clamp(0., 1.) as f32;
        panel(Rect::new(x, y + 15., 124., 4.), LINE);
        panel(Rect::new(x, y + 15., amount * 124., 4.), TEAL);
        panel(Rect::new(x + amount * 124. - 3., y + 9., 6., 16.), TEAL);
        let n = if unit == 1. {
            json!(value as i64)
        } else {
            json!((value * 100.).round() / 100.)
        };
        fit(
            &n.to_string(),
            Rect::new(RIGHT + 290., y, 65., 32.),
            17,
            LIGHT,
        );
        commit.then_some(n)
    }
    fn stat(&mut self, m: V, y: f32, label: &str, v: &mut Value, k: &str, range: (f64, f64, f64)) {
        if let Some(n) = self.number(m, y, label, v[k].as_f64().unwrap_or(0.), range) {
            v[k] = n
        }
    }
    fn header(&mut self, m: V, p: &mut Pack) -> Result<(), String> {
        logo(20., 20.);
        text("Entity editor", 69., 16., 26, LIGHT);
        let old = self.tab;
        tabs(m, Rect::new(252., 13., 373., 38.), &TABS, &mut self.tab);
        if self.tab != old {
            self.reset()
        }
        fit(
            if p.dirty() {
                "Unsaved edits"
            } else {
                "Asset pack"
            },
            Rect::new(641., 13., 174., 38.),
            16,
            if p.dirty() { AMBER } else { DIM },
        );
        for (i, s) in ["Undo", "Redo"].iter().enumerate() {
            let r = Rect::new(824. + i as f32 * 89., 13., 82., 38.);
            let can = p.can(i == 1);
            if face(r, false, m) && can {
                p.history(i == 1)?;
                self.reset()
            }
            fit(s, r, 17, if can { LIGHT } else { DIM });
        }
        if button(Rect::new(1002., 13., 148., 38.), "Save pack", true, m) {
            self.save(p)?
        }
        if button(Rect::new(1158., 13., 102., 38.), "Close", false, m) {
            self.close(p)
        }
        panel(Rect::new(20., 63., 1240., 1.), LINE);
        Ok(())
    }
    fn list(&mut self, m: V, p: &Pack, doc: &mut Value) {
        let prop = self.tab == 2;
        let count = if prop {
            p.catalog.prefabs.len()
        } else {
            p.catalog.creatures.len()
        };
        let selected = if prop {
            &mut self.plan
        } else {
            &mut self.actor
        };
        *selected = (*selected).min(count - 1);
        frame(Rect::new(20., 76., 246., 666.));
        let page = *selected / 10;
        let mut next = *selected;
        let delta = cycle(
            m,
            Rect::new(32., 89., 222., 34.),
            &format!(
                "{}   {}/{}",
                if prop { "Designs" } else { "Roster" },
                page + 1,
                count.div_ceil(10)
            ),
        );
        if delta != 0 {
            next = 10 * step(page, delta, count.div_ceil(10));
        }
        let r = Rect::new(32., 135., 222., 500.);
        if r.contains(m) && mouse_wheel().1 != 0. {
            next = step(next, -(mouse_wheel().1.signum() as i32), count)
        }
        for i in page * 10..count.min(page * 10 + 10) {
            let r = Rect::new(32., 135. + (i % 10) as f32 * 50., 222., 45.);
            if face(r, i == *selected, m) {
                next = i
            }
            let ink = if *selected == i { TEAL } else { LIGHT };
            if prop {
                fit(&p.catalog.prefabs[i].name, r, 18, ink);
            } else {
                actors::icon(p, i, r.x + 27., r.y + 22.);
                fit(
                    &p.catalog.creatures[i].name,
                    Rect::new(r.x + 51., r.y, 164., r.h),
                    17,
                    ink,
                );
            }
        }
        if next != *selected {
            *selected = next;
            self.reset();
            return;
        }
        if prop {
            if button(Rect::new(32., 648., 222., 35.), "New design", false, m) {
                self.plan = props::add_plan(doc, None);
                self.reset()
            }
            if button(Rect::new(32., 691., 222., 38.), "Duplicate design", true, m) {
                self.plan = props::add_plan(doc, Some(self.plan));
                self.reset()
            }
        } else if self.tab == 0 {
            fit(
                &p.catalog.creatures[self.actor].id,
                Rect::new(32., 644., 222., 36.),
                16,
                DIM,
            );
            if button(Rect::new(32., 689., 222., 40.), "Create variant", true, m) {
                self.actor = actors::variant(doc, self.actor);
                self.reset();
            }
        } else {
            fit(
                "Art follows the skin",
                Rect::new(32., 655., 222., 32.),
                17,
                TEAL,
            );
            fit(
                "Variants share its frames.",
                Rect::new(32., 689., 222., 32.),
                16,
                DIM,
            );
        }
    }
    fn draw(&mut self, p: &mut Pack, m: V) -> Result<(), String> {
        let modal = self.dialog.is_some();
        let mouse = if modal { V::splat(-500.) } else { m };
        self.header(mouse, p)?;
        frame(BOARD);
        frame(Rect::new(840., 76., 420., 666.));
        let mut doc = p.docs[self.tab].clone();
        self.list(mouse, p, &mut doc);
        if doc == p.docs[self.tab] {
            match self.tab {
                0 => self.actors(mouse, p, &mut doc),
                1 => self.animation(mouse, p, &mut doc),
                _ => self.props(mouse, p, &mut doc)?,
            }
        }
        if doc != p.docs[self.tab] {
            self.notice.clear();
            self.error = false;
            self.trial = None;
            p.edit(self.tab, doc)?;
        }
        if modal {
            self.modal(m, p)?
        }
        Ok(())
    }
}
pub async fn run() {
    prevent_quit();
    let mut state = State {
        tab: if arg("--props") {
            2
        } else if arg("--animation") {
            1
        } else {
            0
        },
        ..Default::default()
    };
    let mut pack = Pack::open(pack_dir());
    let mut frames = 0;
    loop {
        let m = ui(v(1280., 800.));
        match &mut pack {
            Ok(p) => {
                if is_quit_requested() {
                    state.close(p)
                }
                if let Err(e) = state.draw(p, m) {
                    state.notify(e)
                }
                if state.exit {
                    break;
                }
                let hint = if state.notice.is_empty() {
                    ["Test a creature below its portrait. Click to move the target or right-click to blast.",
                    "Paint with the left button. Right-click erases. Art changes affect every creature with this skin.",
                    "Select a part to change its behavior. Test runs a disposable copy in the physics engine."][state.tab]
                } else {
                    &state.notice
                };
                fit(
                    hint,
                    Rect::new(20., 754., 1240., 36.),
                    17,
                    if state.error { AMBER } else { TEAL },
                );
            }
            Err(e) => {
                text("Cannot open entity pack", 46., 54., 28, AMBER);
                fit(e, Rect::new(46., 114., 1180., 48.), 18, LIGHT);
                if button(Rect::new(46., 205., 160., 44.), "Close", false, m) || is_quit_requested()
                {
                    break;
                }
            }
        }
        frames += 1;
        if frames == 20 && arg("--capture") {
            capture_ui("entity-editor");
            break;
        }
        next_frame().await;
    }
}
