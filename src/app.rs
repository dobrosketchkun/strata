use crate::{
    mine::{Input, Mine, Zoom, DISPLAY, START, VIEW},
    scenes::*,
    view::{color, mine_frame, Canvas},
    world::Tool,
    *,
};
use macroquad::prelude::*;
mod atlas;
mod mixer;
pub use mixer::run as material_editor;
mod inspector;
mod pack_files;
mod studio;
pub use studio::run as entity_editor;
mod editor;
pub use atlas::run as world_editor;
mod log;
mod performance;
mod powers;
mod spells;
pub use spells::run as ability_editor;
mod progress;
pub mod projects;
mod sample;
mod settings;
mod spawner;
mod ui;
use ui::*;
static WORLD_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PACK_WARNING: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn pack_dir() -> std::path::PathBuf {
    std::env::var_os("STRATA_ASSETS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "asset-pack".into())
}
fn load_materials() -> Result<(), String> {
    let path = pack_dir().join("materials.json");
    match std::fs::read_to_string(&path) {
        Ok(data) => engine::materials::install(data.trim_start_matches('\u{feff}')),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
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
fn app_directory() {
    #[cfg(feature = "portable")]
    {
        let exe = std::env::current_exe().expect("locate portable application");
        std::env::set_current_dir(exe.parent().expect("application directory"))
            .expect("open portable directory");
    }
}
pub fn init() {
    app_directory();
    if let Err(e) = load_materials() {
        eprintln!("Invalid materials.json: {e}");
        if arg("--check-world")
            || arg("--check-materials")
            || arg("--check-entities")
            || arg("--check-scripts")
        {
            std::process::exit(1);
        }
        let _ = PACK_WARNING.set(format!(
            "Bundled materials in use. Pack error: {}",
            e.chars().take(65).collect::<String>()
        ));
    }
    let pack = engine::materials::registry();
    if arg("--check-materials") {
        println!(
            "{} materials ({} added)",
            pack.materials().len(),
            pack.extras().len()
        );
        for m in pack.extras() {
            println!("  {}   {}   {:?}", m.id, m.name, m.phase);
        }
        std::process::exit(0);
    }
    if let Err(e) = entities::load(&pack_dir()) {
        eprintln!("Invalid entity pack: {e}");
        if arg("--check-world") || arg("--check-entities") || arg("--check-scripts") {
            std::process::exit(1);
        }
        let _ = PACK_WARNING.set(format!(
            "Using bundled entities. {}",
            e.chars().take(72).collect::<String>()
        ));
    }
    let pack = entities::catalog();
    if arg("--check-entities") || arg("--check-scripts") {
        if let Err(e) = pack.scripts().check() {
            eprintln!("behaviors.rhai: {e}");
            std::process::exit(1);
        }
        println!("Scripts   {}", pack.scripts().names().join(", "));
        for c in &pack.creatures {
            if let Some(brain) = &c.brain {
                println!("AI   {}   {brain}", c.id);
            }
        }
        for a in pack.rules.abilities.iter().chain(&pack.rules.events) {
            println!("{}   {}", a.name, a.script);
        }
        println!(
            "{} creatures, {} prefabs",
            pack.creatures.len(),
            pack.prefabs.len()
        );
        for c in &pack.creatures {
            println!("{}   {}", c.id, c.name);
        }
        for p in &pack.prefabs {
            println!("{}   {:?}", p.name, p.blueprint.size());
        }
        std::process::exit(0);
    }
    init_threads();
}
fn init_threads() {
    let threads = std::thread::available_parallelism()
        .map_or(4, usize::from)
        .min(8);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .expect("start workers");
}
pub fn init_world(seed: u32) {
    let choice = std::env::args().skip_while(|s| s != "--world").nth(1);
    if arg("--world") && choice.is_none() {
        eprintln!("Expected layout name after --world");
        std::process::exit(1);
    }
    if let Err(e) = worldgen::load(&pack_dir(), choice.as_deref(), seed) {
        eprintln!("Invalid world.json: {e}");
        if arg("--check-world") || arg("--world") {
            std::process::exit(1)
        }
        let _ = PACK_WARNING.set(format!("World pack error: {e}"));
        WORLD_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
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
    let mut settings = settings::Settings::new(true);
    let mut n = number("--scene", settings.live.experiment as i64)
        .clamp(1, EXPERIMENTS.len() as i64) as usize;
    let mut w = scene(n);
    let mut canvas = Canvas::new(w.size);
    let texture = canvas.texture();
    let mut clock = Clock::default();
    let mut paused = arg("--paused") || settings.live.start_paused;
    let mut editor = editor::Editor::default();
    let mut log = log::Log::default();
    log.open = arg("--events");
    if arg("--editor") || arg("--scripts") {
        editor.toggle();
        if arg("--scripts") {
            editor.scripts();
        }
        paused = true
    }
    let mut radius = settings.live.brush as f32;
    let mut selected = initial_tool(n);
    let mut page = tool_page(selected);
    let extras = engine::materials::registry().extras();
    let page_count = PAGES.len() + extras.len().div_ceil(12);
    if arg("--pack") && page_count > 3 {
        page = 3;
    }
    let max_scroll = EXPERIMENTS.len() - 5;
    let mut scroll = (n - 1).min(max_scroll);
    let mut wall = None;
    let mut was_wood = false;
    let mut last = None;
    let area = Rect::new(20., 76., 960., 540.);

    let mut frames = 0;
    let mut blast_wait = 0.;
    let mut monitor = performance::Monitor::new(area);
    let mut wait_release = false;
    monitor.lighting = settings.live.lighting;
    loop {
        let frame_start = std::time::Instant::now();
        let dt = get_frame_time();
        let m = ui(v(1264., 774.));
        if settings.open() {
            wait_release = true;
            canvas.lighting = monitor.lighting;
            canvas.render(&w, (0, 0), (0, 0), None);
            canvas.draw(&texture, v(0., 31.), v(1264., 711.));
            if settings.dialog(v(1264., 774.), m) {
                radius = settings.live.brush as f32;
                monitor.lighting = settings.live.lighting;
            }
            monitor.clear();
            frames += 1;
            if frames == 32 && arg("--capture") {
                capture_ui("main");
                break;
            }
            next_frame().await;
            continue;
        }
        let pointer = (m - v(area.x, area.y)) / 3.;
        let click = is_mouse_button_pressed(MouseButton::Left);
        let left = is_mouse_button_down(MouseButton::Left);
        wait_release &= left && !click;
        let right = is_mouse_button_down(MouseButton::Right);
        let wheel = mouse_wheel().1.signum() * if mouse_wheel().1 == 0. { 0. } else { 1. };

        logo(20., 21.);
        text("STRATA", 68., 18., 30, LIGHT);
        panel(Rect::new(190., 19., 1., 32.), LINE);
        text("MATTER LAB", 210., 12., 14, DIM);
        text(
            if editor.open {
                "Workshop"
            } else if editor.testing() {
                "Playtest"
            } else {
                EXPERIMENTS[n - 1].0
            },
            210.,
            31.,
            23,
            LIGHT,
        );
        if button(
            Rect::new(414., 18., 126., 34.),
            if editor.open {
                "Close editor"
            } else if editor.testing() {
                "Back to edit"
            } else {
                "Editor"
            },
            editor.open,
            m,
        ) {
            editor.return_to_edit(&mut w);
            paused = true;
            wall = None;
            last = None;
        }
        for (x, title, count) in [
            (570., "PARTICLES", w.p.len()),
            (691., "BODIES", w.rigid.parts.len()),
        ] {
            text(title, x, 14., 13, DIM);
            text(&count.to_string(), x, 32., 20, LIGHT)
        }
        monitor.toggle(Rect::new(764., 18., 92., 34.), m);
        monitor.slide(m);
        let over_world = !wait_release && area.contains(m) && !monitor.covers(m);
        let (state, ink) = if paused {
            ("PAUSED", AMBER)
        } else {
            ("RUNNING", TEAL)
        };
        panel(Rect::new(864., 18., 74., 34.), PANEL);
        fit(state, Rect::new(864., 18., 74., 34.), 14, ink);
        settings.gear(Rect::new(944., 18., 36., 34.), m);
        frame(Rect::new(18., 74., 964., 544.));
        if w.tick == 0 {
            log.clear()
        }
        frame(Rect::new(996., 16., 250., 301.));
        if button(
            Rect::new(1010., 71., 129., 34.),
            if log.open { "Experiments" } else { "Event log" },
            false,
            m,
        ) {
            log.open = !log.open
        }
        if log.open {
            log.panel(w.tick, m, wheel)
        } else {
            text("Experiments", 1012., 30., 23, LIGHT);
            text(
                &format!("{:02} / {}", n, EXPERIMENTS.len()),
                1167.,
                35.,
                16,
                TEAL,
            );

            if arrow(Rect::new(1151., 71., 36., 34.), false, m) {
                scroll = scroll.saturating_sub(1)
            }
            if arrow(Rect::new(1194., 71., 36., 34.), true, m) {
                scroll = (scroll + 1).min(max_scroll)
            }
            if Rect::new(1005., 68., 245., 249.).contains(m) {
                scroll = (scroll as i32 - wheel as i32).clamp(0, max_scroll as i32) as usize
            }
            let bar = Rect::new(1227., 123., 6., 182.);
            if left && bar.contains(m) {
                scroll = (((m.y - 123.) / 182. * EXPERIMENTS.len() as f32 - 2.5).round() as i32)
                    .clamp(0, max_scroll as i32) as usize
            }
            panel(bar, 0x263950);
            let row = bar.h / EXPERIMENTS.len() as f32;
            panel(
                Rect::new(bar.x, bar.y + scroll as f32 * row, 6., 5. * row),
                TEAL,
            );
            for i in 0..5 {
                let k = i + scroll;

                let r = Rect::new(1010., 119. + i as f32 * 38., 208., 34.);
                let active = k + 1 == n;
                let picked = face(r, active, m);
                text(
                    &format!("{:02}", k + 1),
                    1021.,
                    r.y + 9.,
                    15,
                    if active { TEAL } else { DIM },
                );
                text(
                    EXPERIMENTS[k].0,
                    1056.,
                    r.y + 7.,
                    17,
                    if active { TEAL } else { LIGHT },
                );
                if picked {
                    monitor.clear();
                    editor.reset();
                    n = k + 1;
                    settings.live.experiment = n;
                    w = scene(n);
                    selected = initial_tool(n);
                    page = tool_page(selected);
                    clock = Clock::default();
                    wall = None
                }
            }
        }
        if editor.open {
            editor.panel(&mut w, m)
        } else {
            frame(Rect::new(996., 327., 250., 378.));
            text("Physics", 1013., 341., 22, LIGHT);
            panel(Rect::new(1013., 648., 215., 1.), LINE);
            for (i, &(name, min, max)) in PARAMS.iter().enumerate() {
                let y = 378. + i as f32 * 45.;
                text(name, 1014., y, 18, LIGHT);
                fit(
                    &format!("{:.2}", w.params[i]),
                    Rect::new(1157., y, 76., 20.),
                    16,
                    TEAL,
                );
                slider(1017., y + 28., 209., &mut w.params[i], (min, max), m)
            }
        }
        if over_world && editor.painting() {
            radius = (radius + settings.live.wheel(wheel)).clamp(1., 26.)
        }
        if !editor.open {
            slider(1124., 676., 102., &mut radius, (1., 26.), m);
            radius = radius.round();
            text(&format!("Brush  {}", radius), 1014., 666., 18, LIGHT);
        }
        if button(
            Rect::new(996., 716., 82., 42.),
            if editor.open {
                "Test"
            } else if paused {
                "Play"
            } else {
                "Pause"
            },
            paused,
            m,
        ) {
            if editor.open {
                editor.playtest(&mut w);
                paused = editor.open;
            } else {
                paused = !paused
            }
        }
        let step = button(Rect::new(1085., 716., 73., 42.), "Step", false, m);
        if step {
            if editor.open {
                editor.remember(&w);
                editor.brush()
            }
            paused = true
        }
        if button(
            Rect::new(1165., 716., 81., 42.),
            if editor.testing() { "Stop" } else { "Reset" },
            false,
            m,
        ) {
            monitor.clear();
            if editor.testing() {
                editor.return_to_edit(&mut w);
                paused = true;
            } else {
                editor.reset();
                w = scene(n);
                clock = Clock::default();
                wall = None
            }
        }
        let tabs = [
            "Matter",
            "Alchemy",
            "Wilds",
            if page_count > 4 { "Pack 1" } else { "Pack" },
            "Pack 2",
            "Pack 3",
        ];
        for (i, s) in tabs.iter().take(page_count).enumerate() {
            let r = if page_count == 3 {
                Rect::new(20., 628. + 28. * i as f32, 114., 26.)
            } else {
                let row = if page_count == 4 { 42. } else { 28. };
                Rect::new(
                    20. + (i % 2) as f32 * 58.,
                    628. + row * (i / 2) as f32,
                    56.,
                    row - 2.,
                )
            };
            if button(r, s, i == page, m) {
                page = i
            }
        }
        let mut hint = EXPERIMENTS[n - 1].2;
        if n == 21 && initial_tool(n) == 3 {
            hint = "Restore the bundled Moon materials to try the still.";
        }
        for (i, k) in material_page(page).into_iter().chain([6, 8, 7]).enumerate() {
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
            if tool_button(r, k, selected == k, m) {
                if editor.open {
                    editor.brush()
                }
                selected = k
            }
            if r.contains(m) {
                hint = tool_hint(k)
            }
        }

        if editor.open && !wait_release && !monitor.covers(m) {
            editor.input(&mut w, pointer)
        }
        frame(Rect::new(20., 720., 960., 38.));
        if let Some(message) = PACK_WARNING.get().filter(|_| !editor.open) {
            fit(message, Rect::new(29., 722., 935., 34.), 16, AMBER);
        } else if let Some(fault) = gameplay::fault(&w).filter(|_| !editor.open) {
            fit(&fault, Rect::new(29., 722., 935., 34.), 16, AMBER);
        } else if w.overflow {
            text("Particle limit reached", 34., 729., 17, AMBER);
        } else {
            stamp(34., 732., [8, 0, 8, 8, 8, 8, 8], AMBER);
            if editor.open && !Rect::new(20., 625., 960., 90.).contains(m) {
                let message = if editor.painting() {
                    format!("Brush {radius}    {}", editor.hint())
                } else {
                    editor.hint()
                };
                fit(&message, Rect::new(54., 722., 745., 34.), 16, LIGHT);
            } else {
                fit(hint, Rect::new(54., 722., 916., 34.), 16, LIGHT);
            }
        }
        blast_wait -= dt;
        let mut probe = monitor.begin(frame_start, &mut w, !paused);
        let active = if right { 8 } else { selected };
        let drawing = over_world && (left || right) && editor.painting();
        if editor.open && drawing && last.is_none() {
            editor.remember(&w)
        }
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
                    w.paint(q, radius, brush(active))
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
            gameplay::advance(&mut w, None);
            log.record(&w);
        }
        if let Some(p) = &mut probe {
            p.simulated(&mut w, &clock);
        }
        canvas.lighting = monitor.lighting;
        canvas.render(&w, (0, 0), (0, 0), None);
        if let Some(p) = &mut probe {
            p.rendered();
        }
        canvas.draw(&texture, v(20., 76.), v(960., 540.));
        if let Some(p) = &mut probe {
            p.submitted();
        }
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
        if editor.open {
            editor.draw(&w, pointer, v(area.x, area.y))
        }
        if over_world {
            let (name, ink) = canvas.inspect(cell(pointer.clamp(V::ZERO, xy(w.size) - V::ONE)));
            panel(Rect::new(806., 724., 168., 30.), PANEL);
            panel(Rect::new(813., 732., 14., 14.), ink);
            draw_rectangle_lines(813., 732., 14., 14., 2., color(DIM));
            let object = log
                .open
                .then(|| {
                    w.rigid
                        .parts
                        .iter()
                        .find_map(|(&h, b)| w.rigid.contains(h, b, pointer).then_some(b.id()))
                })
                .flatten();
            let label = object.map(|id| format!("{name} #{}", id.get()));
            fit(
                label.as_deref().unwrap_or(name),
                Rect::new(832., 724., 140., 30.),
                16,
                AMBER,
            );
            if editor.painting() {
                draw_circle_lines(m.x, m.y, radius * 3., 1.5, color(palette(active)))
            }
        }
        monitor.draw(&w, None, m, !paused);
        settings.live.lighting = monitor.lighting;
        if !left {
            settings.live.brush = radius as u8;
        }
        settings.sync();
        frames += 1;
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if frames == 32 && arg("--capture") {
            capture_ui("main");
            break;
        }
        next_frame().await;
        if canvas.lighting == monitor.lighting {
            monitor.record(probe);
        }
    }
}
fn field_kit(
    g: &mut Mine,
    mouse: V,
    tool: &mut usize,
    progress: &mut progress::Progress,
    shelf: &mut sample::Shelf,
    powers: &mut powers::Panel,
    destinations: &mut usize,
) -> bool {
    draw_rectangle(0., 0., 1152., 648., color(0x060e19).with_alpha(0.74));

    frame(Rect::new(106., 46., 940., 556.));
    logo(132., 65.);
    text("Field kit", 184., 63., 27, LIGHT);
    progress.header(g, mouse);
    if button(Rect::new(932., 63., 88., 32.), "Close", false, mouse) {
        return true;
    }

    let map = g.map.clone();
    let current = map.at(g.pos.y as i32);
    let mut guide = &current.guide;
    let pages = map.biomes.len().div_ceil(5);
    if pages > 1 {
        if button(Rect::new(879., 174., 36., 30.), "<", false, mouse) {
            *destinations = (*destinations + pages - 1) % pages;
        }
        if button(Rect::new(984., 174., 36., 30.), ">", false, mouse) {
            *destinations = (*destinations + 1) % pages;
        }
        fit(
            &format!("{} / {}", *destinations + 1, pages),
            Rect::new(915., 174., 69., 30.),
            15,
            DIM,
        );
    }
    for (slot, biome) in map
        .biomes
        .iter()
        .skip(*destinations * 5)
        .take(5)
        .enumerate()
    {
        let i = biome.style as usize;
        let x = 132. + slot as f32 * 179.;
        let r = Rect::new(x, 115., 171., 56.);
        let ink = biome
            .rim
            .unwrap_or([0xaed681, AMBER, 0x8adbff, 0xe89ef6, 0xff8357][i]);
        let icon = [
            [8, 28, 62, 28, 62, 127, 8],
            [127, 99, 85, 73, 65, 65, 65],
            [8, 42, 28, 127, 28, 42, 8],
            [28, 54, 119, 127, 8, 8, 28],
            [4, 12, 26, 58, 119, 119, 42],
        ][i];
        if face(r, biome.index == current.index, mouse) {
            g.visit(biome);
            return true;
        }
        stamp(x + 13., 136., biome.icon.unwrap_or(icon), ink);
        fit(&biome.name, Rect::new(x + 30., 115., 137., 56.), 18, ink);
        if r.contains(mouse) {
            guide = &biome.guide
        }
    }
    fit(
        guide,
        Rect::new(132., 174., if pages > 1 { 735. } else { 888. }, 30.),
        16,
        DIM,
    );
    panel(Rect::new(132., 209., 888., 1.), LINE);
    let extras = engine::materials::registry().extras();
    for (i, label) in ["Standard", "Pack", "Powers"].into_iter().enumerate() {
        if i == 1 && extras.is_empty() {
            continue;
        }
        if button(
            Rect::new(681. + i as f32 * 114., 214., 111., 33.),
            label,
            [!shelf.open && !powers.open, shelf.open, powers.open][i],
            mouse,
        ) {
            shelf.open = i == 1;
            powers.open = i == 2;
        }
    }
    if powers.open {
        text("Expedition powers", 132., 219., 20, TEAL);
        return powers.draw(g, mouse, tool);
    }
    text("Materials and tools", 132., 219., 20, LIGHT);
    if !shelf.open || extras.len() <= 12 {
        text(
            "Select a tool, then hold left click in the world.",
            333.,
            222.,
            16,
            DIM,
        );
    }
    if shelf.open {
        let picked = shelf.draw(mouse, tool, extras.len());
        if picked {
            g.powers.clear();
        }
        return picked;
    }
    let mut hovered = *tool;
    for (n, k) in FIELD_TOOLS.into_iter().enumerate() {
        let r = Rect::new(
            132. + (n % 6) as f32 * 149.,
            255. + (n / 6) as f32 * 48.,
            141.,
            41.,
        );
        if tool_button(r, k, *tool == k && g.powers.equipped().is_none(), mouse) {
            g.powers.clear();
            *tool = k;
            return true;
        }

        if r.contains(mouse) {
            hovered = k
        }
    }
    let hint = match hovered {
        23 => "Paint a permanent barrier. Only Erase can remove it.",
        8 => "Chip stone or split timber with the left button.",
        _ => tool_hint(hovered),
    };
    fit(hint, Rect::new(125., 548., 900., 34.), 18, LIGHT);
    false
}

fn capture_ui(name: &str) {
    std::fs::create_dir_all("target/previews").unwrap();
    get_screen_data().export_png(&format!("target/previews/{name}-ui.png"));
}
fn resize_view(g: &mut Mine, canvas: &mut Canvas, texture: &mut Texture2D, zoom: Zoom) {
    if g.zoom != zoom {
        g.zoom = zoom;
        let lighting = canvas.lighting;
        *canvas = Canvas::new(zoom.size());
        canvas.lighting = lighting;
        *texture = canvas.texture();
    }
}
pub async fn expedition(seed: u32) {
    prevent_quit();
    let (progress, g, resumed) = progress::Progress::start(seed);
    play(g, progress, resumed).await;
}

enum EndRun {
    Exit,
    ResetTest,
}

async fn play(mut g: Mine, mut progress: progress::Progress, resumed: bool) -> EndRun {
    let testing = progress.test_start.is_some();
    let mut settings = if testing {
        settings::Settings::playtest()
    } else {
        settings::Settings::new(false)
    };
    let mut frames = 0;
    let seed = g.seed;
    if !resumed {
        g.zoom = settings.live.zoom;
    }
    settings.show_zoom(g.zoom);
    let mut canvas = Canvas::new(g.zoom.size());
    let mut texture = canvas.texture();
    let display = xy(DISPLAY);
    let bg = Canvas::background(seed);
    let mut clock = Clock::default();
    let mut paused = resumed || arg("--paused") || (!testing && settings.live.start_paused);
    let mut queued = None;
    let mut kick_mode = false;
    let mut kick = None;
    let mut attacking = false;
    let mut destinations = g.map.at(g.pos.y as i32).index as usize / 5;
    let mut kit = arg("--kit") || arg("--powers");
    let mut powers = powers::Panel::new(arg("--powers"));
    let mut shelf = sample::Shelf::new();
    shelf.open &= !powers.open;
    let mut tool = 6usize;
    let mut paint_at = 0;
    let mut timber_stroke = false;
    let mut field = editor::Field::default();
    let mut prior_zoom = g.zoom;
    if arg("--prefabs") || arg("--creatures") || arg("--scripts") {
        field.start(&mut g, &mut canvas, &mut texture, arg("--creatures"));
    }
    let mut target = g.pos + v(40., 0.);
    let mut monitor = performance::Monitor::new(Rect::new(0., 0., display.x, display.y));
    monitor.lighting = settings.live.lighting;
    loop {
        let frame_start = std::time::Instant::now();
        let m = ui_with_header(v(1152., 716.), if testing { 56. } else { 0. });
        let mut step = false;
        if testing {
            match atlas::test_bar(&g, m, !kit && !field.open && g.health > 0) {
                atlas::TestAction::End(end) => {
                    // Keep the last world frame visible through the transition.
                    canvas.draw(&texture, V::ZERO, display);
                    return end;
                }
                atlas::TestAction::Step => {
                    paused = true;
                    step = true;
                    queued = None;
                    kick = None;
                }
                atlas::TestAction::None => {}
            }
        }
        progress.poll();
        let escape = is_key_pressed(KeyCode::Escape);
        if is_quit_requested()
            || (escape && !settings.open() && !field.open && !kit && !progress.modal())
        {
            if timber_stroke {
                g.world.release();
                g.world.rebuild();
                timber_stroke = false;
            }
            if progress.closing(&g) {
                break;
            }
            next_frame().await;
            continue;
        }
        canvas.lighting = monitor.lighting;
        if progress.modal() {
            attacking = false;
            queued = None;
            kick = None;
            mine_frame(&g, &mut canvas, &bg, target);
            canvas.draw(&texture, V::ZERO, display);
            match progress.dialog(&g, m) {
                progress::Action::Quit => break,
                progress::Action::Restart => {
                    monitor.clear();
                    g = Mine::new(seed);
                    g.zoom = settings.live.zoom;
                    progress.restarted();
                    canvas = Canvas::new(g.zoom.size());
                    texture = canvas.texture();
                    clock = Clock::default();
                    target = g.pos + v(40., 0.);
                    paused = true;
                    kit = false;
                    paint_at = 0;
                    tool = 6;
                    kick_mode = false;
                }
                progress::Action::Stay => {}
            }
            next_frame().await;
            continue;
        }
        if settings.open() {
            attacking = false;
            queued = None;
            kick = None;
            mine_frame(&g, &mut canvas, &bg, target);
            canvas.draw(&texture, V::ZERO, display);
            if settings.dialog(v(1152., 716.), m) {
                monitor.lighting = settings.live.lighting;
                resize_view(&mut g, &mut canvas, &mut texture, settings.live.zoom);
            }
            monitor.clear();
            frames += 1;
            if frames == 32 && arg("--capture") {
                capture_ui(if testing { "playtest" } else { "expedition" });
                break;
            }
            next_frame().await;
            continue;
        }
        if field.open {
            mine_frame(&g, &mut canvas, &bg, target);
            canvas.draw(&texture, V::ZERO, display);
            field.ui(&mut g, m);
            if !field.open {
                resize_view(&mut g, &mut canvas, &mut texture, prior_zoom);
            }
            frames += 1;
            if frames == 32 && arg("--capture") {
                capture_ui(if testing { "playtest" } else { "expedition" });
                break;
            }
            next_frame().await;
            continue;
        }
        let click = is_mouse_button_pressed(MouseButton::Left);
        let down = g.health == 0;
        panel(Rect::new(0., 648., 1152., 68.), PANEL);
        panel(Rect::new(0., 648., 1152., 2.), LINE);
        monitor.toggle(Rect::new(441., 654., 84., 29.), m);
        let gear = Rect::new(531., 654., 36., 29.);
        if testing {
            if button(
                gear,
                if monitor.lighting { "Lit" } else { "Flat" },
                monitor.lighting,
                m,
            ) {
                monitor.lighting = !monitor.lighting;
            }
        } else {
            settings.gear(gear, m);
        }
        settings.show_zoom(g.zoom);
        if !kit {
            monitor.slide(m);
        }
        let inside = point_in(m, display) && !kit && !monitor.covers(m);
        if button(Rect::new(12., 655., 123., 29.), "Field kit", kit, m) && !down {
            kit = !kit;
            attacking = false;
            queued = None;
            kick = None;
        }
        let mut wheel = if inside {
            settings.live.wheel(mouse_wheel().1)
        } else {
            0.
        };
        if button(Rect::new(595., 683., 34., 29.), "-", false, m) {
            wheel = -1.;
        }
        if button(Rect::new(692., 683., 34., 29.), "+", false, m) {
            wheel = 1.;
        }
        let zoom = g.zoom.step(wheel);
        if zoom != g.zoom {
            settings.live.zoom = zoom;
            resize_view(&mut g, &mut canvas, &mut texture, zoom);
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
        if timber_stroke && !(attacking && inside) {
            g.world.release();
            g.world.rebuild();
            timber_stroke = false;
        }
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
        if button(
            Rect::new(737., 662., 94., 39.),
            if tool != 6 || g.powers.equipped().is_some() {
                "Blast"
            } else {
                "Kick"
            },
            kick_mode,
            m,
        ) {
            kick_mode = tool == 6 && g.powers.equipped().is_none() && !kick_mode;
            g.powers.clear();
            tool = 6;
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
            progress.revive(&mut g);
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
        let running = !paused && !kit && !down;
        let mut probe = monitor.begin(frame_start, &mut g.world, running);
        for _ in 0..clock.due(get_frame_time() as f64, !running, step) {
            if g.health == 0 {
                break;
            }
            let before = g.origin;
            let mut aim = queued
                .take()
                .or_else(|| (!kick_mode && inside && attacking).then_some(target));
            if tool != 6 {
                if let Some(point) = aim.take() {
                    if g.world.tick >= paint_at && !down {
                        let near = (point - g.pos + v(0., 5.)).abs().cmple(v(9., 12.)).all();
                        if !near || !matches!(brush(tool), Tool::Paint(_)) {
                            g.world.paint(point - g.origin, 5., brush(tool));
                            timber_stroke = brush(tool) == Tool::Paint(WOOD);
                        }
                        paint_at = g.world.tick + 3;
                    }
                }
            }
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
                aim,
            });
            if let Some(p) = &mut probe {
                p.streamed(before, &g);
            }
        }
        if let Some(p) = &mut probe {
            p.simulated(&mut g.world, &clock);
        }
        if running && !timber_stroke {
            progress.autosave(&g, settings.live.autosave);
        }
        mine_frame(&g, &mut canvas, &bg, target);
        if let Some(p) = &mut probe {
            p.rendered();
        }
        canvas.draw(&texture, V::ZERO, display);
        if let Some(p) = &mut probe {
            p.submitted();
        }
        if !kit {
            monitor.draw(&g.world, Some(g.active_chunks()), m, running);
        }
        settings.live.lighting = monitor.lighting;
        settings.sync();
        if g.health == 0 {
            panel(Rect::new(377., 250., 398., 150.), PANEL);
            fit("Miner down", Rect::new(377., 267., 398., 42.), 32, LIGHT);
            if button(
                Rect::new(459., 331., 234., 43.),
                "Return to landing",
                true,
                m,
            ) {
                progress.revive(&mut g)
            }
        }
        if kit
            && field_kit(
                &mut g,
                m,
                &mut tool,
                &mut progress,
                &mut shelf,
                &mut powers,
                &mut destinations,
            )
        {
            kit = false;
            kick_mode = false;
            paint_at = 0;
            queued = None;
            attacking = false;
        }
        let creatures = kit
            && !shelf.open
            && !powers.open
            && button(
                Rect::new(802., 495., 216., 41.),
                "Place creatures",
                false,
                m,
            );
        if kit
            && !shelf.open
            && !powers.open
            && (creatures || button(Rect::new(579., 495., 216., 41.), "Prefabs", false, m))
        {
            kit = false;
            prior_zoom = g.zoom;
            field.start(&mut g, &mut canvas, &mut texture, creatures);
            attacking = false;
            kick = None;
            queued = None;
        }
        fit(
            &g.map.at(g.pos.y as i32).name,
            Rect::new(10., 685., 128., 26.),
            17,
            0xffcd7e,
        );

        stamp(150., 663., [0, 54, 127, 127, 62, 28, 8], 0xff6974);
        panel(Rect::new(172., 666., 90., 9.), 0x422833);
        panel(
            Rect::new(172., 666., 0.9 * g.health as f32, 9.),
            if g.health > 30 { 0xef606b } else { 0xff9b3c },
        );
        for i in 1..10 {
            panel(Rect::new(172. + i as f32 * 9., 666., 1., 9.), PANEL)
        }
        let pos = g.pos - START;
        text(&g.health.to_string(), 270., 660., 16, LIGHT);
        fit(
            &format!("X {:.0}    Y {:.0}", pos.x, pos.y),
            Rect::new(302., 654., 134., 29.),
            16,
            DIM,
        );
        let brush_hint = format!(
            "Left  {}     Field kit  Change tool or travel",
            tool_name(tool)
        );
        let pause_hint;
        let script_fault = g.script_fault();
        let ability_hint = g.powers.selected().zip(g.powers.equipped()).map(|(a, s)| {
            if s.timer > 0 {
                format!("{}    /    {:.1} s", a.name, s.timer as f32 / 60.)
            } else {
                format!("Left   {}     /     Ready", a.name)
            }
        });
        fit(
            if PACK_WARNING.get().is_some() {
                "Pack error   /   Bundled defaults in use"
            } else if let Some(message) = &script_fault {
                message
            } else if kit {
                "Field kit open"
            } else if paused {
                pause_hint = progress.pause_hint();
                &pause_hint
            } else if g.blocked || g.world.overflow {
                "Simulation capacity reached"
            } else if kick_mode {
                "Left  Kick nearby object or enemy     Click Kick to switch back to Blast"
            } else if let Some(hint) = &ability_hint {
                hint
            } else if tool != 6 {
                &brush_hint
            } else {
                "Walk A/D     Rise W/S     Right Fly     Left Blast     Wheel Zoom"
            },
            Rect::new(143., 683., 445., 29.),
            17,
            LIGHT,
        );
        show_mouse(!inside || down);
        if inside && !down {
            let (name, c) = canvas.inspect(cell(g.zoom.pixel(m)));
            panel(Rect::new(575., 663., 14., 14.), c);
            draw_rectangle_lines(575., 663., 14., 14., 1., color(DIM));
            fit(name, Rect::new(592., 656., 136., 27.), 17, AMBER);
            for d in [V::X, -V::X, V::Y, -V::Y] {
                let p = m + d * 4.;
                let q = m + d * 10.;
                draw_line(p.x, p.y, q.x, q.y, 2., color(0xfff8ce))
            }
        }
        if !inside {
            fit(
                if kick_mode {
                    "Kick"
                } else if let Some(a) = g.powers.selected() {
                    &a.name
                } else {
                    tool_name(tool)
                },
                Rect::new(571., 656., 157., 27.),
                17,
                TEAL,
            );
        }
        if escape {
            kit = false;
        }
        frames += 1;
        if frames == 32 && arg("--capture") {
            capture_ui(if testing { "playtest" } else { "expedition" });
            break;
        }
        next_frame().await;
        if canvas.lighting == monitor.lighting {
            monitor.record(probe);
        }
    }
    EndRun::Exit
}
pub fn snapshot(mine: bool, seed: u32) {
    let dir = std::path::Path::new("target/previews");
    std::fs::create_dir_all(dir).unwrap();
    if mine {
        view::animation_sheet().export("target/previews/creatures.png");
        let mut g = Mine::new(seed);
        let bg = Canvas::background(seed);
        let mut c = Canvas::new(VIEW);
        for biome in &worldgen::active().biomes {
            g.visit(biome);
            for _ in 0..12 {
                g.advance(Input::default())
            }
            mine_frame(&g, &mut c, &bg, g.pos + V::X * 40.);
            c.export(
                dir.join(format!("region-{}.png", biome.id))
                    .to_str()
                    .unwrap(),
            )
        }
        let mut g = Mine::new(seed);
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
        let mut w = scene(number("--scene", 1).clamp(1, EXPERIMENTS.len() as i64) as usize);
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
            gameplay::advance(&mut w, None);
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
