use super::super::{
    atlas::{cycle, step},
    inspector::edit_text,
};
use super::*;
use library::Library;

const PER_PAGE: usize = 10;
const PROJECTS: usize = 9;
#[derive(Clone, Copy)]
enum InputKind {
    New,
    Clone,
    Export,
    Seed,
}
struct Prompt {
    kind: InputKind,
    value: String,
    replace: bool,
}
struct Home {
    lib: Library,
    stamp: Vec<Option<(u64, std::time::SystemTime)>>,
    check_at: f64,
    job: Option<Job>,
    report: Option<Report>,
    cover: Option<Texture2D>,
    group: usize,
    scroll: usize,
    project_start: usize,
    start: usize,
    prompt: Option<Prompt>,
    message: String,
    error: bool,
}
fn reveal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        fs::create_dir_all(path).map_err(|e| e.to_string())?
    }
    let opener = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(path)
        .spawn()
        .map_err(|e| format!("Cannot open folder / {e}"))?;
    Ok(())
}

impl Home {
    fn new() -> Result<Self, String> {
        let root = std::env::current_dir().map_err(|e| e.to_string())?;
        let lib = Library::open(root.join("projects"), root.join(pack_dir()))?;
        let project_start = lib.index / PROJECTS * PROJECTS;
        let mut home = Self {
            lib,
            stamp: vec![],
            check_at: 0.,
            job: None,
            report: None,
            cover: None,
            group: 1,
            scroll: 0,
            project_start,
            start: 1,
            prompt: None,
            message: String::new(),
            error: false,
        };
        home.refresh()?;
        Ok(home)
    }
    fn launch(&mut self, task: Task) -> Result<(), String> {
        if self.job.is_some() {
            return Ok(());
        }
        let p = self.lib.current();
        let mut options = self.lib.options();
        if let Some(report) = &self.report {
            options.layout = Some(report.layout.clone())
        }
        let req = Request {
            name: p.name().into(),
            task,
            options,
            start: self.start,
            equip: None,
        };
        self.job = Some(Job::launch(&p.assets, &p.workshop, &req, &[])?);
        self.error = false;
        self.message.clear();
        Ok(())
    }
    fn refresh(&mut self) -> Result<(), String> {
        self.stamp = library::stamp(&self.lib.current().assets);
        self.check_at = get_time() + 1.;
        self.report = None;
        self.cover = None;
        self.launch(Task::Inspect(self.start))
    }
    fn poll(&mut self) -> Result<(), String> {
        let Some(job) = self.job.as_mut() else {
            if self.prompt.is_none() && get_time() > self.check_at {
                self.check_at = get_time() + 1.;
                if library::stamp(&self.lib.current().assets) != self.stamp {
                    self.refresh()?
                }
            }
            return Ok(());
        };
        let reply = match job.poll() {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(()),
            Err(e) => {
                self.job = None;
                return Err(e);
            }
        };
        let job = self.job.take().unwrap();
        match reply {
            Reply::Overview(r) => {
                let bytes =
                    fs::read(job.dir.path().join("cover.rgba")).map_err(|e| e.to_string())?;
                if bytes.len() != (COVER.0 * COVER.1 * 4) as usize {
                    return Err("Invalid preview size".into());
                }
                let tex = Texture2D::from_rgba8(COVER.0 as u16, COVER.1 as u16, &bytes);
                tex.set_filter(FilterMode::Nearest);
                self.cover = Some(tex);
                self.start = r.biome;
                self.report = Some(r);
            }
            Reply::Error(e) => return Err(e),
            Reply::Switch(page) => self.launch(Task::Open(page, None))?,
            Reply::Done => self.refresh()?,
        }
        Ok(())
    }
    fn ask(&mut self, kind: InputKind) {
        let value = if matches!(kind, InputKind::Seed) {
            self.lib.options().seed.to_string()
        } else {
            self.lib.suggest(matches!(kind, InputKind::Export))
        };
        self.prompt = Some(Prompt {
            kind,
            value,
            replace: true,
        });
        self.message.clear();
        while get_char_pressed().is_some() {}
    }
    fn modal(&mut self, m: V) -> Result<(), String> {
        let p = self.prompt.as_mut().unwrap();
        draw_rectangle(0., 0., 1280., 800., color(DARK).with_alpha(0.88));
        frame(Rect::new(336., 283., 608., 218.));
        let title = match p.kind {
            InputKind::New => "New project from bundled assets",
            InputKind::Clone => "Duplicate the selected asset pack",
            InputKind::Export => "Export to a new folder under exports",
            InputKind::Seed => "Playtest seed (0 to 4294967295)",
        };
        if let Some(apply) = edit_text(
            m,
            title,
            &mut p.value,
            if matches!(p.kind, InputKind::Seed) {
                10
            } else {
                36
            },
            &mut p.replace,
        ) {
            if apply {
                match p.kind {
                    InputKind::Seed => {
                        let seed = p
                            .value
                            .trim()
                            .parse()
                            .map_err(|_| "Enter an integer between 0 and 4294967295")?;
                        self.lib.select(
                            self.lib.index,
                            Options {
                                seed,
                                ..self.lib.options()
                            },
                        )?;
                        self.refresh()?;
                    }
                    InputKind::Export => {
                        let path = self.lib.create(p.value.trim(), true, true)?;
                        self.message = format!(
                            "Exported eight definitions to {}",
                            path.join("asset-pack").display()
                        );
                        self.error = false;
                    }
                    kind => {
                        self.lib
                            .create(p.value.trim(), matches!(kind, InputKind::Clone), false)?;
                        self.project_start = self.lib.index / PROJECTS * PROJECTS;
                        self.start = 1;
                        self.scroll = 0;
                        self.refresh()?;
                    }
                }
            } else {
                self.message.clear()
            }
            self.prompt = None;
        }
        Ok(())
    }
    fn header(&mut self, m: V) -> Result<(), String> {
        logo(20., 20.);
        text("Strata Studio", 69., 17., 27, LIGHT);
        panel(Rect::new(261., 15., 1., 36.), LINE);
        fit(
            self.lib.current().name(),
            Rect::new(279., 11., 311., 44.),
            21,
            TEAL,
        );
        if button(Rect::new(610., 14., 129., 39.), "Open folder", false, m) {
            reveal(&self.lib.current().assets)?
        }
        let ready = self.report.is_some();
        for (i, label) in ["Export pack", "Test in Lab", "Playtest"]
            .into_iter()
            .enumerate()
        {
            let r = Rect::new(748. + i as f32 * 173., 14., 166., 39.);
            if face(r, i == 2 && ready, m) && ready {
                match i {
                    0 => self.ask(InputKind::Export),
                    1 => self.launch(Task::Lab)?,
                    _ => self.launch(Task::Play(self.start))?,
                }
            }
            if i == 2 {
                draw_triangle(
                    v(r.x + 20., 25.),
                    v(r.x + 20., 42.),
                    v(r.x + 33., 33.5),
                    color(if ready { TEAL } else { DIM }),
                );
            }
            fit(
                label,
                r,
                18,
                if !ready {
                    DIM
                } else if i == 2 {
                    TEAL
                } else {
                    LIGHT
                },
            );
        }
        panel(Rect::new(20., 67., 1240., 1.), LINE);
        Ok(())
    }
    fn projects(&mut self, m: V) -> Result<(), String> {
        let area = Rect::new(20., 83., 238., 652.);
        frame(area);
        text("Projects", 35., 99., 22, LIGHT);
        if button(Rect::new(164., 96., 80., 33.), "Refresh", false, m) {
            self.lib.scan()?;
            self.project_start = self.lib.index / PROJECTS * PROJECTS;
            self.refresh()?;
            return Ok(());
        }
        let n = self.lib.projects.len();
        let delta = cycle(
            m,
            Rect::new(34., 560., 210., 34.),
            &format!(
                "{} / {}",
                self.project_start / PROJECTS + 1,
                n.div_ceil(PROJECTS)
            ),
        );
        let wheel = if area.contains(m) {
            mouse_wheel().1.clamp(-1., 1.) as i32
        } else {
            0
        };
        self.project_start = step(
            self.project_start / PROJECTS,
            delta - wheel,
            n.div_ceil(PROJECTS),
        ) * PROJECTS;
        for i in self.project_start..n.min(self.project_start + PROJECTS) {
            let r = Rect::new(34., 144. + (i - self.project_start) as f32 * 45., 210., 40.);
            let on = i == self.lib.index;
            let click = face(r, on, m);
            let c = if on { TEAL } else { LIGHT };
            stamp(
                45.,
                r.y + 13.,
                [48, 127, 65, 65, 65, 65, 127],
                if on { TEAL } else { DIM },
            );
            fit(
                self.lib.projects[i].name(),
                Rect::new(66., r.y, 172., r.h),
                17,
                c,
            );
            if click && !on {
                self.lib.switch(i)?;
                self.start = 1;
                self.scroll = 0;
                self.refresh()?;
                break;
            }
        }
        panel(Rect::new(34., 608., 210., 1.), LINE);
        if button(Rect::new(34., 625., 210., 41.), "New project", true, m) {
            self.ask(InputKind::New)
        }
        if button(Rect::new(34., 676., 210., 41.), "Duplicate pack", false, m) {
            self.ask(InputKind::Clone)
        }
        Ok(())
    }
    fn world(&mut self, m: V) -> Result<(), String> {
        frame(Rect::new(272., 83., 632., 412.));
        text("Start biome", 288., 101., 20, LIGHT);
        let Some(report) = &self.report else {
            fit(
                if self.error {
                    "Check the pack warning below"
                } else {
                    "Generating world preview..."
                },
                Rect::new(288., 240., 600., 48.),
                19,
                DIM,
            );
            return Ok(());
        };
        let biomes = &report.rows[0];
        let change = cycle(
            m,
            Rect::new(542., 95., 346., 35.),
            &biomes[self.start].label,
        );
        draw_texture_ex(
            self.cover.as_ref().unwrap(),
            288.,
            143.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(v(600., 278.)),
                ..Default::default()
            },
        );
        draw_rectangle_lines(288., 143., 600., 278., 2., color(LINE));
        let mut opt = self.lib.options();
        text("Layout", 288., 451., 17, DIM);
        let layout = cycle(m, Rect::new(351., 442., 218., 35.), &report.layout);
        text("Seed", 609., 451., 17, DIM);
        let seed = cycle(m, Rect::new(661., 442., 227., 35.), &opt.seed.to_string());
        if change != 0 {
            self.start = step(self.start, change, biomes.len());
            self.refresh()?;
        } else if layout != 0 || seed != 0 {
            if layout != 0 {
                let i = report
                    .layouts
                    .iter()
                    .position(|id| id == &report.layout)
                    .unwrap();
                opt.layout = Some(report.layouts[step(i, layout, report.layouts.len())].clone());
                self.start = 1;
            }
            opt.seed = opt.seed.wrapping_add_signed(seed);
            self.lib.select(self.lib.index, opt)?;
            self.refresh()?;
        } else if Rect::new(695., 442., 159., 35.).contains(m)
            && is_mouse_button_pressed(MouseButton::Left)
        {
            self.ask(InputKind::Seed)
        }
        Ok(())
    }
    fn tools(&mut self, m: V) -> Result<(), String> {
        for (i, (page, label, detail, icon, c)) in [
            (
                Page::World,
                "World",
                "Biomes and structures",
                [8, 28, 58, 115, 99, 127, 127],
                0x65dbbb,
            ),
            (
                Page::Materials,
                "Materials",
                "Physics and reactions",
                [8, 8, 28, 62, 127, 127, 62],
                0x65c4ff,
            ),
            (
                Page::Creatures,
                "Entities",
                "Creatures, art and props",
                [34, 62, 127, 85, 127, 62, 34],
                0xffba69,
            ),
            (
                Page::Abilities,
                "Abilities",
                "Spells and world events",
                [6, 12, 24, 63, 6, 12, 24],
                0xcba8ff,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 272. + (i % 2) as f32 * 323.;
            let y = 509. + (i / 2) as f32 * 119.;
            let r = Rect::new(x, y, 309., 107.);
            if face(r, false, m) {
                self.launch(Task::Open(page, (i == 0).then_some(self.start)))?;
            }
            panel(Rect::new(x, y, 4., 107.), c);
            for (j, row) in icon.iter().enumerate() {
                for k in 0..7 {
                    if row & (64 >> k) != 0 {
                        panel(
                            Rect::new(x + 24. + k as f32 * 5., y + 35. + j as f32 * 5., 5., 5.),
                            c,
                        )
                    }
                }
            }
            text(label, x + 80., y + 25., 22, LIGHT);
            text(detail, x + 80., y + 57., 16, DIM);
            text(">", x + 282., y + 40., 21, c);
        }
        Ok(())
    }
    fn browser(&mut self, m: V) -> Result<(), String> {
        let area = Rect::new(918., 83., 342., 652.);
        frame(area);
        text("Asset browser", 934., 100., 22, LIGHT);
        let Some(report) = &self.report else {
            return Ok(());
        };
        fit(
            &format!("{} / 8 local files", report.local),
            Rect::new(1102., 95., 140., 34.),
            15,
            DIM,
        );
        for (i, page) in Page::ALL.iter().enumerate() {
            let (column, total) = if i < 4 { (i, 4) } else { (i - 4, 3) };
            let width = 315. / total as f32;
            if button(
                Rect::new(
                    934. + column as f32 * width,
                    143. + (i / 4) as f32 * 40.,
                    width - 5.,
                    35.,
                ),
                page.title(),
                self.group == i,
                m,
            ) {
                self.group = i;
                self.scroll = 0;
            }
        }
        let page = Page::ALL[self.group];
        let rows = &report.rows[self.group];
        let n = rows.len();
        let pages = n.div_ceil(PER_PAGE).max(1);
        let delta = cycle(
            m,
            Rect::new(934., 682., 310., 36.),
            &format!(
                "{} items    /    {} of {pages}",
                n,
                self.scroll.min(pages - 1) + 1
            ),
        );
        let wheel = if area.contains(m) {
            mouse_wheel().1.clamp(-1., 1.) as i32
        } else {
            0
        };
        self.scroll = step(self.scroll.min(pages - 1), delta - wheel, pages);
        let first = self.scroll * PER_PAGE;
        let mut selected = None;
        for (i, a) in rows.iter().enumerate().skip(first).take(PER_PAGE) {
            let y = 236. + (i - first) as f32 * 43.;
            let r = Rect::new(934., y, 310., 39.);
            if face(r, false, m) {
                selected = Some(i)
            }
            panel(Rect::new(946., y + 11., 17., 17.), a.color);
            fit(&a.label, Rect::new(968., y, 155., 39.), 17, LIGHT);
            fit(&a.detail, Rect::new(1127., y, 110., 39.), 15, DIM);
        }
        if n == 0 {
            fit(
                "Open the editor to create an entry.",
                Rect::new(934., 264., 310., 54.),
                16,
                DIM,
            )
        }
        if let Some(i) = selected {
            self.launch(Task::Open(page, Some(i)))?
        }
        Ok(())
    }
    fn draw(&mut self, m: V) -> Result<(), String> {
        let modal = self.prompt.is_some();
        let mouse = if modal || self.job.is_some() {
            V::splat(-1000.)
        } else {
            m
        };
        self.header(mouse)?;
        self.projects(mouse)?;
        self.world(mouse)?;
        self.tools(mouse)?;
        self.browser(mouse)?;
        if modal {
            self.modal(m)?
        }
        Ok(())
    }
    fn status(&self) {
        let message = if let Some(job) = &self.job {
            match job.task {
                Task::Inspect(_) => "Checking definitions and rendering terrain...".into(),
                Task::Open(..) => {
                    "Editor is open. Choose Projects in its toolbar to return.".into()
                }
                _ => "Temporary preview running. Close the preview to return.".into(),
            }
        } else if !self.message.is_empty() {
            self.message.clone()
        } else {
            format!(
                "{}    /    Click an asset to edit it. Playtests use temporary worlds.",
                self.lib.current().assets.display()
            )
        };
        fit(
            &message,
            Rect::new(20., 750., 1240., 37.),
            17,
            if self.error { AMBER } else { TEAL },
        );
    }
}

pub(super) async fn run() {
    let mut home = Home::new();
    let mut frames = 0;
    loop {
        let m = ui(v(1280., 800.));
        let mut loading = false;
        match &mut home {
            Ok(h) => {
                if let Err(e) = h.poll().and_then(|_| h.draw(m)) {
                    h.message = e;
                    h.error = true;
                }
                h.status();
                loading = h.job.is_some();
            }
            Err(e) => {
                text("Cannot open Studio", 42., 61., 26, AMBER);
                fit(e, Rect::new(40., 114., 1200., 44.), 19, LIGHT);
                if button(Rect::new(42., 194., 124., 42.), "Close", false, m) {
                    return;
                }
            }
        }
        frames += 1;
        if frames >= 12 && (!loading || frames > 1200) && arg("--capture") {
            capture_ui("studio");
            return;
        }
        next_frame().await;
    }
}
