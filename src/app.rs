use crate::{
    fluid::COLORS,
    mine::{Input, Mine, Zoom, DISPLAY, START, VIEW},
    scenes::*,
    view::{color, mine_frame, Canvas},
    world::Tool,
    *,
};
use macroquad::prelude::*;
const LIGHT: u32 = 0xe4edf9;
const DIM: u32 = 0x99aec4;
const TEAL: u32 = 0x61e7cf;
const DARK: u32 = 0x0d141e;
const PANEL: u32 = 0x192536;
fn panel(r: Rect, c: u32) {
    draw_rectangle(r.x, r.y, r.w, r.h, color(c))
}
thread_local! {
    static FACE: Option<Font> = ["C:/Windows/Fonts/segoeui.ttf","/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf","/System/Library/Fonts/Supplemental/Arial.ttf"]
        .into_iter().find_map(|path|std::fs::read(path).ok().and_then(|data|load_ttf_font_from_bytes(&data).ok()));
}
fn text(s: &str, x: f32, y: f32, size: u16, c: u32) {
    FACE.with(|face| {
        draw_text_ex(
            s,
            x,
            y + size as f32 * 0.81,
            TextParams {
                font: face.as_ref(),
                font_size: size,
                color: color(c),
                ..Default::default()
            },
        )
    });
}
fn fit(s: &str, r: Rect, size: u16, c: u32) {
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
    text(
        s,
        r.x + (r.w - dim.width) * 0.5,
        r.y + (r.h - size as f32) * 0.5,
        size,
        c,
    )
}
fn button(r: Rect, s: &str, on: bool, mouse: V) -> bool {
    let hot = r.contains(mouse);
    panel(
        r,
        if on {
            0x21544e
        } else if hot {
            0x354b61
        } else {
            0x223346
        },
    );
    fit(s, r, 18, if on { TEAL } else { LIGHT });
    hot && is_mouse_button_pressed(MouseButton::Left)
}
fn slider(x: f32, y: f32, w: f32, value: &mut f32, range: (f32, f32), m: V) {
    if is_mouse_button_down(MouseButton::Left)
        && Rect::new(x - 5., y - 10., w + 10., 20.).contains(m)
    {
        *value = range.0 + ((m.x - x) / w).clamp(0., 1.) * (range.1 - range.0)
    }
    let pos = x + w * (*value - range.0) / (range.1 - range.0);
    draw_line(x, y, x + w, y, 3., color(0x374962));
    draw_line(x, y, pos, y, 3., color(TEAL));
    draw_circle(pos, y, 5., color(TEAL))
}
fn ui(size: V) -> V {
    clear_background(color(DARK));
    let mut camera = Camera2D::from_display_rect(Rect::new(0., 0., size.x, size.y));
    let actual = v(screen_width(), screen_height());
    let scale = (actual / size).min_element();
    camera.zoom = V::splat(2. * scale) / actual;
    set_camera(&camera);
    let p: V = mouse_position().into();
    (p - actual * 0.5) / scale + size * 0.5
}
fn palette(i: usize) -> u32 {
    match BRUSH[i] {
        Tool::Pour(k) => COLORS[k as usize],
        Tool::Paint(ROCK) => 0x8493a9,
        Tool::Paint(WOOD) => 0xd28c56,
        Tool::Paint(WALL) => 0x67c6ca,
        _ => 0xffce95,
    }
}
pub fn arg(key: &str) -> bool {
    std::env::args().any(|s| s == key)
}
pub fn number(key: &str, default: i64) -> i64 {
    let mut a = std::env::args();
    while let Some(s) = a.next() {
        if s == key {
            return a
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or_else(|| panic!("Expected integer after {key}"));
        }
    }
    default
}
pub fn init() {
    let threads = std::thread::available_parallelism()
        .map_or(4, usize::from)
        .min(8);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .expect("start workers");
}
pub fn config(title: &str, w: i32, h: i32) -> Conf {
    Conf {
        window_title: title.into(),
        window_width: w,
        window_height: h,
        window_resizable: true,
        ..Default::default()
    }
}
pub async fn sandbox() {
    let mut n = number("--scene", 1).clamp(1, 13) as usize;
    let mut w = scene(n);
    let mut canvas = Canvas::new(w.size);
    let texture = canvas.texture();
    let mut clock = Clock::default();
    let mut paused = arg("--paused");
    let mut radius = 9f32;
    let mut page = usize::from((14..23).contains(&EXPERIMENTS[n - 1].1));
    let mut selected = EXPERIMENTS[n - 1].1;
    let mut scroll = (n - 1).min(8);
    let mut wall = None;
    let mut was_wood = false;
    let mut last = None;
    let area = Rect::new(20., 76., 960., 540.);

    let mut frames = 0;
    let mut blast_wait = 0.;
    loop {
        let dt = get_frame_time();
        let m = ui(v(1264., 774.));
        let pointer = (m - v(area.x, area.y)) / 3.;
        let click = is_mouse_button_pressed(MouseButton::Left);
        let left = is_mouse_button_down(MouseButton::Left);
        let right = is_mouse_button_down(MouseButton::Right);
        let wheel = mouse_wheel().1.signum() * if mouse_wheel().1 == 0. { 0. } else { 1. };
        text("STRATA", 20., 15., 34, TEAL);
        text(
            &format!("Matter sandbox   /   {}", EXPERIMENTS[n - 1].0),
            164.,
            25.,
            19,
            LIGHT,
        );
        fit(
            &format!(
                "Rust   /   {} particles    {} bodies    {} fps",
                w.p.len(),
                w.rigid.parts.len(),
                get_fps()
            ),
            Rect::new(547., 12., 433., 40.),
            18,
            DIM,
        );
        panel(Rect::new(996., 16., 258., 743.), PANEL);
        text("EXPERIMENTS", 1014., 33., 21, TEAL);
        text(&format!("{:02}   /   13", n), 1014., 80., 20, DIM);
        if button(Rect::new(1162., 74., 36., 35.), "Up", false, m) {
            scroll = scroll.saturating_sub(1)
        }
        if button(Rect::new(1203., 74., 38., 35.), "Dn", false, m) {
            scroll = (scroll + 1).min(8)
        }
        if Rect::new(1005., 68., 245., 249.).contains(m) {
            scroll = (scroll as i32 - wheel as i32).clamp(0, 8) as usize
        }
        let bar = Rect::new(1233., 123., 10., 182.);
        if left && bar.contains(m) {
            scroll = (((m.y - 123.) / 182. * 13. - 2.5).round() as i32).clamp(0, 8) as usize
        }
        panel(bar, 0x263950);
        panel(
            Rect::new(bar.x, bar.y + scroll as f32 * 14., 10., 70.),
            TEAL,
        );
        for i in 0..5 {
            let k = i + scroll;
            if button(
                Rect::new(1013., 121. + i as f32 * 38., 211., 34.),
                &format!("{:02}   {}", k + 1, EXPERIMENTS[k].0),
                k + 1 == n,
                m,
            ) {
                n = k + 1;
                w = scene(n);
                selected = EXPERIMENTS[k].1;
                page = usize::from((14..23).contains(&selected));
                clock = Clock::default();
                wall = None
            }
        }
        text("PHYSICS", 1014., 333., 20, TEAL);
        for (i, &(name, min, max)) in PARAMS.iter().enumerate() {
            let y = 368. + i as f32 * 48.;
            text(name, 1014., y, 18, LIGHT);
            text(&format!("{:.2}", w.params[i]), 1167., y, 17, DIM);
            slider(1017., y + 29., 220., &mut w.params[i], (min, max), m)
        }
        if area.contains(m) {
            radius = (radius + wheel).clamp(1., 26.)
        }
        slider(1124., 686., 114., &mut radius, (1., 26.), m);
        radius = radius.round();
        text(&format!("Brush  {}", radius), 1014., 675., 18, LIGHT);
        if button(
            Rect::new(1012., 712., 75., 36.),
            if paused { "Play" } else { "Pause" },
            paused,
            m,
        ) {
            paused = !paused
        }
        let step = button(Rect::new(1093., 712., 68., 36.), "Step", false, m);
        if step {
            paused = true
        }
        if button(Rect::new(1167., 712., 74., 36.), "Reset", false, m) {
            w = scene(n);
            clock = Clock::default();
            wall = None
        }
        for (i, s) in ["Matter", "Alchemy"].iter().enumerate() {
            if button(
                Rect::new(20., 630. + 41. * i as f32, 114., 36.),
                s,
                i == page,
                m,
            ) {
                page = i
            }
        }
        let mut hint = EXPERIMENTS[n - 1].2;
        for (i, k) in PAGES[page].into_iter().chain([6, 8, 7]).enumerate() {
            let r = if i < 12 {
                Rect::new(
                    142. + (i % 6) as f32 * 121.,
                    630. + (i / 6) as f32 * 41.,
                    116.,
                    36.,
                )
            } else {
                Rect::new(870., 628. + (i - 12) as f32 * 28., 110., 26.)
            };
            if button(r, TOOLS[k], selected == k, m) {
                selected = k
            }
            panel(Rect::new(r.x, r.y, 4., r.h), palette(k));
            if r.contains(m) {
                hint = HINTS[k]
            }
        }
        text(hint, 20., 728., 18, DIM);
        if w.overflow {
            text("Particle limit reached", 755., 728., 18, 0xff9755)
        }
        blast_wait -= dt;
        let active = if right { 8 } else { selected };
        let drawing = area.contains(m) && (left || right);
        if was_wood && (!drawing || active != 5) {
            w.release();
            w.rebuild()
        }
        was_wood = drawing && active == 5;
        if drawing {
            if active == 23 {
                if click {
                    wall = Some(cell(pointer))
                }
            } else if active != 6 || blast_wait <= 0. || click {
                let prev: V = last.unwrap_or(pointer);
                let steps = if active == 6 {
                    1
                } else {
                    (prev.distance(pointer) / radius).ceil().max(1.) as usize
                };
                for j in 1..=steps {
                    let q = prev.lerp(pointer, j as f32 / steps as f32);
                    w.paint(q, radius, BRUSH[active])
                }
                if active == 6 {
                    blast_wait = 0.15
                }
            }
        }
        last = drawing.then_some(pointer);
        let mut preview = None;
        if let Some(a) = wall {
            let mut b = cell(pointer.clamp(V::ZERO, v(319., 179.)));
            if (a.0 - b.0).abs() >= (a.1 - b.1).abs() {
                b.1 = a.1
            } else {
                b.0 = a.0
            }
            if !left {
                w.wall(a, b, radius as i32);
                wall = None
            } else {
                preview = Some((xy(a), xy(b)))
            }
        }
        for _ in 0..clock.due(dt as f64, paused, step) {
            w.advance(None)
        }
        canvas.render(&w, (0, 0), (0, 0), None);
        canvas.draw(&texture, v(20., 76.), v(960., 540.));
        if let Some((a, b)) = preview {
            let start = a.min(b) - V::splat(radius);
            let dim = (a - b).abs() + V::splat(radius * 2. + 1.);
            let p = start * 3. + v(20., 76.);
            draw_rectangle(
                p.x,
                p.y,
                dim.x * 3.,
                dim.y * 3.,
                Color::new(0.4, 0.9, 0.9, 0.54),
            )
        }
        if area.contains(m) {
            draw_circle_lines(m.x, m.y, radius * 3., 1.5, color(palette(active)))
        }
        frames += 1;
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if frames == 32 && arg("--capture") {
            std::fs::create_dir_all("target/previews").unwrap();
            get_screen_data().export_png("target/previews/main-ui.png");
            break;
        }
        next_frame().await;
    }
}
pub async fn expedition(seed: u32) {
    let mut frames = 0;
    let mut g = Mine::new(seed);
    let mut canvas = Canvas::new(g.zoom.size());
    let mut texture = canvas.texture();
    let display = xy(DISPLAY);
    let bg = Canvas::background(seed);
    let mut clock = Clock::default();
    let mut paused = arg("--paused");
    let mut queued = None;
    let mut kick_mode = false;
    let mut kick = None;
    let mut attacking = false;
    let mut target = START + v(40., 0.);
    loop {
        let m = ui(v(1152., 716.));
        let inside = point_in(m, display);
        let click = is_mouse_button_pressed(MouseButton::Left);
        let down = g.health == 0;
        let mut wheel = if inside { mouse_wheel().1 } else { 0. };
        if button(Rect::new(595., 683., 34., 29.), "-", false, m) {
            wheel = -1.;
        }
        if button(Rect::new(692., 683., 34., 29.), "+", false, m) {
            wheel = 1.;
        }
        let zoom = g.zoom.step(wheel);
        if zoom != g.zoom {
            g.zoom = zoom;
            canvas = Canvas::new(zoom.size());
            texture = canvas.texture();
        }
        fit(
            match zoom {
                Zoom::Wide => "Wide",
                Zoom::Medium => "Mid",
                Zoom::Close => "Close",
            },
            Rect::new(629., 683., 63., 29.),
            16,
            TEAL,
        );
        // A click on the revival panel must not fire into the landing on the next frame.
        if click {
            attacking = inside && !down && !paused;
        }
        attacking &= is_mouse_button_down(MouseButton::Left) && !down && !paused;
        if inside && !down {
            target = g.viewport() + g.zoom.pixel(m);
            if !paused
                && (is_mouse_button_pressed(MouseButton::Middle)
                    || is_key_pressed(KeyCode::E)
                    || click && kick_mode)
            {
                kick = Some(target)
            } else if click && !paused {
                queued = Some(target)
            }
        }
        if button(Rect::new(737., 662., 94., 39.), "Kick", kick_mode, m) {
            kick_mode = !kick_mode;
            kick = None;
            queued = None;
        }
        if button(
            Rect::new(838., 662., 94., 39.),
            if g.hover { "Hover on" } else { "Hover off" },
            g.hover,
            m,
        ) || is_key_pressed(KeyCode::F)
        {
            g.hover = !g.hover
        }
        if button(
            Rect::new(939., 662., 94., 39.),
            if down { "Revive" } else { "Home" },
            false,
            m,
        ) {
            g.home();
            kick = None;
            queued = None
        }
        if button(
            Rect::new(1040., 662., 94., 39.),
            if paused { "Play" } else { "Pause" },
            paused,
            m,
        ) || is_key_pressed(KeyCode::P)
        {
            paused = !paused;
            kick = None;
            queued = None
        }
        if down {
            paused = false;
            queued = None;
            kick = None;
        }
        let key = is_key_down;
        for _ in 0..clock.due(get_frame_time() as f64, paused, false) {
            g.advance(Input {
                axis: ((key(KeyCode::D) || key(KeyCode::Right)) as i32
                    - (key(KeyCode::A) || key(KeyCode::Left)) as i32) as f32,
                lift: key(KeyCode::W) || key(KeyCode::Space) || key(KeyCode::Up),
                down: key(KeyCode::S) || key(KeyCode::Down),
                fly: (inside && is_mouse_button_down(MouseButton::Right)).then_some(target),
                kick: kick.take().or_else(|| {
                    (inside
                        && (is_mouse_button_down(MouseButton::Middle)
                            || key(KeyCode::E)
                            || kick_mode && attacking))
                        .then_some(target)
                }),
                aim: queued
                    .take()
                    .or_else(|| (!kick_mode && inside && attacking).then_some(target)),
            })
        }
        mine_frame(&g, &mut canvas, &bg, target);
        canvas.draw(&texture, V::ZERO, display);
        if g.health == 0 {
            panel(Rect::new(377., 250., 398., 150.), PANEL);
            fit("Miner down", Rect::new(377., 267., 398., 42.), 32, LIGHT);
            if button(
                Rect::new(459., 331., 234., 43.),
                "Return to landing",
                true,
                m,
            ) {
                g.home()
            }
        }
        text("THE SUMP", 16., 658., 23, 0xffcd7e);
        panel(Rect::new(146., 667., 106., 9.), 0x452533);
        panel(
            Rect::new(146., 667., 1.06 * g.health as f32, 9.),
            if g.health > 30 { 0xe74b5e } else { 0xff9b3c },
        );
        let pos = g.pos - START;
        text(
            &format!(
                "{} HP    X {:.0}   Y {:.0}    {} fps",
                g.health,
                pos.x,
                pos.y,
                get_fps()
            ),
            262.,
            661.,
            16,
            DIM,
        );
        text(
            if paused {
                "Paused"
            } else if g.blocked || g.world.overflow {
                "Simulation capacity reached"
            } else if kick_mode {
                "Left  Kick nearby object or enemy     Click Kick to switch back to Blast"
            } else {
                "A/D  Walk     W/S  Rise / descend     Right  Fly     Left  Blast     Wheel  Zoom"
            },
            16.,
            686.,
            17,
            LIGHT,
        );
        show_mouse(!inside || down);
        if inside && !down {
            let (name, c) = canvas.inspect(cell(g.zoom.pixel(m)));
            panel(Rect::new(532., 663., 14., 14.), c);
            draw_rectangle_lines(532., 663., 14., 14., 1., color(DIM));
            text(name, 556., 660., 18, 0xffda99);
            for d in [V::X, -V::X, V::Y, -V::Y] {
                let p = m + d * 4.;
                let q = m + d * 10.;
                draw_line(p.x, p.y, q.x, q.y, 2., color(0xfff8ce))
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        frames += 1;
        if frames == 32 && arg("--capture") {
            std::fs::create_dir_all("target/previews").unwrap();
            get_screen_data().export_png("target/previews/expedition-ui.png");
            break;
        }
        next_frame().await;
    }
}
pub fn snapshot(mine: bool, seed: u32) {
    let dir = std::path::Path::new("target/previews");
    std::fs::create_dir_all(dir).unwrap();
    if mine {
        let mut g = Mine::new(seed);
        let bg = Canvas::background(seed);
        let mut c = Canvas::new(VIEW);
        let aim = v(210., 78.);
        for i in 1..=145 {
            g.advance(Input {
                aim: (i == 77).then_some(aim),
                ..Default::default()
            });
            if [70, 84, 145].contains(&i) {
                mine_frame(&g, &mut c, &bg, aim);
                c.export(dir.join(format!("mine-{i}.png")).to_str().unwrap())
            }
        }
    } else {
        let mut w = scene(number("--scene", 1).clamp(1, 13) as usize);
        let mut c = Canvas::new(w.size);
        checks::run(&mut w, 100);
        c.render(&w, (0, 0), (0, 0), None);
        c.export("target/previews/sandbox.png")
    }
}

pub fn stress(fps: i64) {
    use std::time::{Duration, Instant};
    let mut w = scene(1);
    let mut canvas = Canvas::new(w.size);
    let mut clock = Clock::default();
    let frame = Duration::from_secs_f64(1. / fps as f64);
    let mut samples = Vec::new();
    let start = Instant::now();
    let mut last = start;
    while start.elapsed().as_secs_f64() < 6. {
        let now = Instant::now();
        let dt = if samples.is_empty() {
            1. / 60.
        } else {
            (now - last).as_secs_f64()
        };
        last = now;
        for _ in 0..clock.due(dt, false, false) {
            let p = match w.tick {
                12 => Some((50, 100)),
                22 => Some((270, 100)),
                42 => Some((160, 70)),
                55 => Some((32, 150)),
                65 => Some((230, 100)),
                _ => None,
            };
            if let Some(c) = p {
                w.cut(xy(c), 9., Tool::Blast)
            }
            w.advance(None)
        }
        canvas.render(&w, (0, 0), (0, 0), None);
        std::hint::black_box(&canvas.rgb);
        std::thread::sleep(frame.saturating_sub(now.elapsed()));
        samples.push(now.elapsed().as_secs_f64());
    }
    let elapsed = start.elapsed().as_secs_f64();
    samples.sort_by(f64::total_cmp);
    println!(
        "{:.1} fps, {:.2}s elapsed, {:.2}s simulated, {} bodies, p95 {:.1}ms",
        samples.len() as f64 / elapsed,
        elapsed,
        w.tick as f64 / 60.,
        w.rigid.parts.len(),
        samples[samples.len() * 95 / 100] * 1000.
    );
}
