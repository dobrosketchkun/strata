//! Mouse-only ability selection and independent world event switches.
use super::*;

#[derive(Default)]
pub(super) struct Panel {
    pub open: bool,
    pages: [usize; 2],
}

fn icon(id: &str) -> ([u8; 7], u32) {
    match id {
        "frost_jet" => ([9, 42, 28, 127, 28, 42, 72], 0x94ddff),
        "ember_drill" => ([4, 12, 26, 59, 119, 107, 54], 0xff8e47),
        "vault" => ([8, 28, 62, 107, 8, 8, 8], 0xffd366),
        "snowfall" => ([28, 62, 127, 0, 36, 8, 36], 0xc8eaff),
        "cave_dust" => ([127, 118, 100, 36, 0, 34, 8], 0xf7c276),
        "harvest" => ([0, 54, 127, 127, 62, 28, 8], 0xff7b94),
        _ => ([8, 28, 42, 73, 42, 28, 8], TEAL),
    }
}
impl Panel {
    pub fn new(open: bool) -> Self {
        Self {
            open,
            ..Default::default()
        }
    }
    pub fn draw(&mut self, g: &mut Mine, m: V, tool: &mut usize) -> bool {
        let rules = &entities::catalog().rules;
        let mut help =
            "Choose an ability, then aim and hold left click. World events can run together.";
        for (column, entries) in [&rules.abilities, &rules.events].into_iter().enumerate() {
            let x = 132. + column as f32 * 454.;
            let event = column == 1;
            text(
                if event { "World events" } else { "Abilities" },
                x,
                259.,
                21,
                LIGHT,
            );
            let page = &mut self.pages[column];
            let pages = entries.len().div_ceil(3);
            if pages > 1 {
                if button(Rect::new(x + 316., 254., 34., 32.), "<", false, m) {
                    *page = (*page + pages - 1) % pages;
                }
                if button(Rect::new(x + 400., 254., 34., 32.), ">", false, m) {
                    *page = (*page + 1) % pages;
                }
                fit(
                    &format!("{} / {}", *page + 1, pages),
                    Rect::new(x + 350., 254., 50., 32.),
                    15,
                    DIM,
                );
            }
            for (i, e) in entries.iter().skip(*page * 3).take(3).enumerate() {
                let y = 292. + i as f32 * 74.;
                let r = Rect::new(x, y, 434., 67.);
                let on = if event {
                    g.powers.active(&e.script)
                } else {
                    g.powers
                        .selected()
                        .is_some_and(|entry| entry.script == e.script)
                };
                if face(r, on, m) {
                    if event {
                        g.powers.toggle(&e.script).expect("validated event");
                    } else {
                        g.powers.equip(&e.script).expect("validated ability");
                        *tool = 6;
                        return true;
                    }
                }
                let (shape, ink) = icon(&e.script);
                stamp(x + 14., y + 14., shape, ink);
                text(&e.name, x + 39., y + 11., 18, if on { TEAL } else { LIGHT });
                fit_hint(&e.hint, Rect::new(x + 7., y + 30., 420., 32.));
                if r.contains(m) {
                    help = &e.hint;
                }
                let state = match (event, on) {
                    (true, true) => "ON",
                    (true, false) => "OFF",
                    (false, true) => "EQUIPPED",
                    (false, false) => "EQUIP",
                };
                fit(
                    state,
                    Rect::new(x + 341., y + 5., 85., 30.),
                    14,
                    if on { TEAL } else { DIM },
                );
            }
        }
        if button(Rect::new(132., 521., 164., 36.), "Use Blast", false, m) {
            g.powers.clear();
            *tool = 6;
            return true;
        }
        fit(help, Rect::new(309., 521., 710., 36.), 16, LIGHT);
        false
    }
}
