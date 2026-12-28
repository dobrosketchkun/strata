//! Shared pixel controls for the desktop lab and expedition.
use crate::{
    fluid::Kind,
    scenes::{brush, tool_name},
    view::color,
    world::Tool,
    *,
};
use macroquad::prelude::*;

pub(super) const LIGHT: u32 = 0xedf2ee;
pub(super) const DIM: u32 = 0x9eb2c3;
pub(super) const TEAL: u32 = 0x68e4cb;
pub(super) const AMBER: u32 = 0xffc372;
pub(super) const DARK: u32 = 0x0a111a;
pub(super) const PANEL: u32 = 0x14202d;
pub(super) const LINE: u32 = 0x2e4153;

pub(super) fn panel(r: Rect, c: u32) {
    draw_rectangle(r.x, r.y, r.w, r.h, color(c))
}
pub(super) fn frame(r: Rect) {
    panel(r, PANEL);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., color(LINE));
}
pub(super) fn face(r: Rect, on: bool, mouse: V) -> bool {
    let hot = r.contains(mouse);
    let (surface, edge) = match (on, hot) {
        (true, _) => (0x1b4647, TEAL),
        (_, true) => (0x30465a, 0x68829a),
        _ => (0x1c2c3c, 0x304559),
    };
    panel(r, surface);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2., color(edge));
    if on {
        panel(Rect::new(r.x, r.y, 3., r.h), TEAL);
    }
    hot && is_mouse_button_pressed(MouseButton::Left)
}
pub(super) fn button(r: Rect, s: &str, on: bool, mouse: V) -> bool {
    let clicked = face(r, on, mouse);
    fit(s, r, 17, if on { TEAL } else { LIGHT });
    clicked
}
pub(super) fn arrow(r: Rect, down: bool, m: V) -> bool {
    let clicked = face(r, false, m);
    let cy = r.y + r.h / 2.;
    let sign = if down { -1. } else { 1. };
    for i in -3i32..=3 {
        panel(
            Rect::new(
                r.x + r.w / 2. + 2. * i as f32 - 1.,
                cy + sign * (2. * i.abs() as f32 - 3.) - 1.,
                2.,
                3.,
            ),
            LIGHT,
        );
    }
    clicked
}
pub(super) fn slider(x: f32, y: f32, w: f32, value: &mut f32, range: (f32, f32), m: V) {
    let hot = Rect::new(x - 5., y - 10., w + 10., 20.).contains(m);
    if is_mouse_button_down(MouseButton::Left) && hot {
        *value = range.0 + ((m.x - x) / w).clamp(0., 1.) * (range.1 - range.0)
    }
    let pos = (x + w * (*value - range.0) / (range.1 - range.0)).round();
    let ink = if hot { AMBER } else { TEAL };
    panel(Rect::new(x, y - 2., w, 4.), 0x34485b);
    panel(Rect::new(x, y - 2., pos - x, 4.), ink);
    panel(Rect::new(pos - 5., y - 7., 10., 14.), DARK);
    panel(Rect::new(pos - 3., y - 5., 6., 10.), ink)
}

// Seven-pixel stamps, drawn at integer scale to match the world.
pub(super) fn stamp(x: f32, y: f32, rows: [u8; 7], ink: u32) {
    for (j, row) in rows.iter().enumerate() {
        for i in 0..7 {
            if row & (64 >> i) != 0 {
                panel(Rect::new(x + i as f32 * 2., y + j as f32 * 2., 2., 2.), ink);
            }
        }
    }
}
pub(super) fn logo(x: f32, y: f32) {
    for (i, c) in [TEAL, 0x41999c, AMBER].into_iter().enumerate() {
        for j in -4i32..=4 {
            panel(
                Rect::new(
                    x + (j + 4) as f32 * 4.,
                    y + 8. * i as f32 + 2. * (4 - j.abs()) as f32,
                    4.,
                    6.,
                ),
                c,
            )
        }
    }
}
pub(super) fn tool_button(r: Rect, k: usize, on: bool, m: V) -> bool {
    use Kind::*;
    let pressed = face(r, on, m);
    let icon = match brush(k) {
        Tool::Pour(Water | Blood | Oil | Resin | Brine | Elixir) => [8, 8, 28, 62, 58, 62, 28],
        Tool::Pour(Fire | Burning | Lava) => [4, 12, 26, 58, 119, 119, 42],
        Tool::Pour(Smoke | Gas | Steam) => [0, 36, 18, 36, 72, 36, 0],
        Tool::Pour(Snow | Frost) => [8, 42, 28, 127, 28, 42, 8],
        Tool::Pour(Sand | Mud | Ash | Salt | Spark) => [0, 8, 32, 12, 58, 93, 127],
        Tool::Pour(Spore | Gel | Meat) => [0, 28, 58, 126, 103, 62, 12],
        Tool::Pour(Etch) => [28, 8, 8, 20, 62, 127, 62],
        Tool::Pour(Float) => [8, 28, 62, 107, 8, 0, 8],
        Tool::Pour(Glow) => [8, 42, 28, 119, 28, 42, 8],
        Tool::Pour(Ore | Gold) => [28, 54, 99, 65, 34, 20, 8],
        Tool::Pour(kind) => match kind.material().phase {
            engine::materials::Phase::Grain => [8, 0, 8, 34, 20, 42, 119],
            engine::materials::Phase::Liquid => [8, 8, 28, 62, 58, 62, 28],
            engine::materials::Phase::Gas => [0, 36, 18, 36, 72, 36, 0],
        },
        Tool::Paint(WOOD) => [127, 65, 93, 85, 93, 65, 127],
        Tool::Paint(_) => [0, 119, 119, 0, 93, 93, 0],
        Tool::Blast => [9, 42, 28, 127, 28, 42, 72],
        Tool::Erase => [0, 6, 15, 30, 36, 24, 31],
        _ => [3, 7, 14, 28, 56, 48, 64],
    };
    stamp(
        r.x + 10.,
        (r.y + r.h / 2. - 7.).round(),
        icon,
        match brush(k) {
            Tool::Pour(Mud) => 0xc38656,
            Tool::Pour(Blood) => 0xf04359,
            _ => palette(k),
        },
    );
    fit(
        tool_name(k),
        Rect::new(r.x + 24., r.y, r.w - 26., r.h),
        17,
        if on { TEAL } else { LIGHT },
    );
    pressed
}
thread_local! {
    static FACE: Option<Font> = ["C:/Windows/Fonts/segoeui.ttf","/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf","/System/Library/Fonts/Supplemental/Arial.ttf"]
        .into_iter().find_map(|path|std::fs::read(path).ok().and_then(|data|load_ttf_font_from_bytes(&data).ok()));
}
pub(super) fn text(s: &str, x: f32, y: f32, size: u16, c: u32) {
    scaled_text(s, x, y, size, c, 1.);
}
fn scaled_text(s: &str, x: f32, y: f32, size: u16, c: u32, aspect: f32) {
    FACE.with(|face| {
        draw_text_ex(
            s,
            x,
            y + size as f32 * 0.81,
            TextParams {
                font: face.as_ref(),
                font_size: size,
                font_scale_aspect: aspect,
                color: color(c),
                ..Default::default()
            },
        )
    });
}
pub(super) fn fit(s: &str, r: Rect, size: u16, c: u32) {
    let mut size = size;
    while size > 11
        && FACE
            .with(|face| measure_text(s, face.as_ref(), size, 1.))
            .width
            > r.w - 5.
    {
        size -= 1
    }
    let dim = FACE.with(|face| measure_text(s, face.as_ref(), size, 1.));
    // Keep unusually wide pack labels within the button at the minimum font size.
    let width = dim.width.min(r.w - 5.);
    scaled_text(
        s,
        r.x + (r.w - width) * 0.5,
        r.y + (r.h - size as f32) * 0.5,
        size,
        c,
        if dim.width > 0. {
            width / dim.width
        } else {
            1.
        },
    )
}
pub(super) fn fit_hint(s: &str, r: Rect) {
    let width = FACE.with(|face| measure_text(s, face.as_ref(), 13, 1.).width);
    if width <= r.w - 5. {
        fit(s, r, 15, DIM);
        return;
    }
    // Prefer a space near the middle. Unbroken strings still split on a character boundary.
    let center = s.chars().count() / 2;
    let split = s
        .char_indices()
        .enumerate()
        .min_by_key(|(i, (_, ch))| i.abs_diff(center) + if ch.is_whitespace() { 0 } else { 8 })
        .map_or(0, |(_, (at, _))| at);
    let (a, b) = s.split_at(split);
    let h = r.h * 0.5;
    fit(a.trim_end(), Rect::new(r.x, r.y, r.w, h), 14, DIM);
    fit(b.trim_start(), Rect::new(r.x, r.y + h, r.w, h), 14, DIM);
}
pub(super) fn ui(size: V) -> V {
    ui_with_header(size, 0.)
}
/// Reserve space above the normal viewport without shifting game coordinates.
pub(super) fn ui_with_header(size: V, header: f32) -> V {
    clear_background(color(DARK));
    let size = size + v(0., header);
    let mut camera = Camera2D::from_display_rect(Rect::new(0., -header, size.x, size.y));
    let actual = v(screen_width(), screen_height());
    let scale = (actual / size).min_element();
    camera.zoom = V::splat(2. * scale) / actual;
    set_camera(&camera);
    let p: V = mouse_position().into();
    (p - actual * 0.5) / scale + camera.target
}
pub(super) fn palette(i: usize) -> u32 {
    match brush(i) {
        Tool::Pour(k) => k.material().color,
        Tool::Paint(ROCK) => 0x8493a9,
        Tool::Paint(WOOD) => 0xd28c56,
        Tool::Paint(WALL) => 0x67c6ca,
        _ => 0xffce95,
    }
}
