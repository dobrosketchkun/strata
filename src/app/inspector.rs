//! Shared asset editor controls for the right-hand inspector.
use super::{
    atlas::{cycle, step},
    *,
};
use serde_json::{json, Value};
pub(super) const RIGHT: f32 = 856.;
pub(super) const WIDTH: f32 = 388.;

pub(super) fn pick(m: V, r: Rect, current: &str, choices: &[String]) -> Option<String> {
    let delta = cycle(m, r, if current.is_empty() { "None" } else { current });
    if delta == 0 || choices.is_empty() {
        return None;
    }
    let index = choices.iter().position(|s| s == current).unwrap_or(0);
    Some(choices[step(index, delta, choices.len())].clone())
}
pub(super) fn option(
    m: V,
    y: f32,
    label: &str,
    current: &str,
    choices: &[String],
) -> Option<String> {
    text(label, RIGHT, y + 7., 17, DIM);
    pick(
        m,
        Rect::new(RIGHT + 124., y, WIDTH - 124., 33.),
        current,
        choices,
    )
}
pub(super) fn toggle(m: V, y: f32, label: &str, v: &mut Value, k: &str) {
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
pub(super) fn tabs(m: V, r: Rect, labels: &[&str], active: &mut usize) {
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

pub(super) trait Inspector {
    fn drag(&mut self) -> &mut Option<f32>;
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
        // Wide ranges such as lifetimes need more precision near the minimum.
        let curved = lo >= 0. && (hi - lo) / unit >= 10000.;
        if area.contains(m) && is_mouse_button_pressed(MouseButton::Left) {
            *self.drag() = Some(y)
        }
        if *self.drag() == Some(y) && m.x >= 0. {
            let t = ((m.x - x) as f64 / 124.).clamp(0., 1.);
            value = lo + (hi - lo) * if curved { t.powi(3) } else { t };
            if !is_mouse_button_down(MouseButton::Left) {
                *self.drag() = None;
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
        let amount = if hi > lo {
            ((value - lo) / (hi - lo)).clamp(0., 1.) as f32
        } else {
            0.
        };
        let amount = if curved { amount.cbrt() } else { amount };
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
}
