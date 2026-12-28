use super::*;

/// Standalone launchers keep their original UI. A Studio session supplies
/// navigation and can run a temporary pack containing the current draft.
#[derive(Default)]
pub(in crate::app) struct Nav {
    request: Option<Request>,
    pub(in crate::app) focus: Option<usize>,
    page: Option<Page>,
    next: Option<Page>,
    folder: PathBuf,
    preview: Option<Job>,
    message: String,
}
impl Nav {
    pub(super) fn session(
        request: Request,
        page: Page,
        focus: Option<usize>,
        folder: PathBuf,
    ) -> Self {
        Self {
            request: Some(request),
            focus,
            page: Some(page),
            folder,
            ..Default::default()
        }
    }
    pub(in crate::app) fn page(&self) -> Option<Page> {
        self.page
    }
    pub(in crate::app) fn layout(&self) -> Option<&str> {
        self.request.as_ref()?.options.layout.as_deref()
    }
    pub(in crate::app) fn mouse(&self) -> V {
        ui_with_header(
            v(1280., 800.),
            if self.request.is_some() { 56. } else { 0. },
        )
    }
    pub(in crate::app) fn bar(
        &mut self,
        m: V,
        modal: bool,
        docs: &[(&str, &Value)],
        world: Option<(u32, &str, usize)>,
        equip: Option<(bool, &str)>,
    ) -> bool {
        let Some(request) = &self.request else {
            return false;
        };
        if let Some(job) = self.preview.as_mut() {
            match job.poll() {
                Ok(None) => {}
                status => {
                    self.preview = None;
                    self.message = match status {
                        Ok(Some(Reply::Error(e))) | Err(e) => e,
                        _ => String::new(),
                    };
                }
            }
        }
        let mouse = if modal || self.preview.is_some() {
            V::splat(-1000.)
        } else {
            self.next = None;
            m
        };
        panel(Rect::new(0., -56., 1280., 54.), PANEL);
        panel(Rect::new(0., -2., 1280., 2.), LINE);
        if !self.message.is_empty() {
            fit(&self.message, Rect::new(18., -47., 1114., 37.), 17, AMBER);
            if button(Rect::new(1140., -47., 120., 37.), "Dismiss", false, mouse) {
                self.message.clear()
            }
            return false;
        }
        if button(Rect::new(20., -47., 112., 37.), "Projects", false, mouse) {
            return true;
        }
        fit(&request.name, Rect::new(140., -47., 230., 37.), 18, LIGHT);
        for (i, (page, name)) in [
            (Page::World, "World"),
            (Page::Materials, "Materials"),
            (Page::Creatures, "Entities"),
            (Page::Abilities, "Abilities"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.page.unwrap().group() == i;
            if button(
                Rect::new(380. + i as f32 * 134., -47., 127., 37.),
                name,
                active,
                mouse,
            ) && !active
            {
                self.next = Some(page);
                return true;
            }
        }
        if self.preview.is_some() {
            fit(
                "Preview running",
                Rect::new(938., -47., 322., 37.),
                17,
                TEAL,
            );
            return false;
        }
        let lab = button(
            Rect::new(954., -47., 136., 37.),
            "Test in Lab",
            false,
            mouse,
        );
        if lab || button(Rect::new(1098., -47., 162., 37.), "Play draft", true, mouse) {
            let mut req = request.clone();
            let mut index = request.start;
            if let Some((seed, layout, layer)) = world {
                req.options = Options {
                    seed,
                    layout: Some(layout.into()),
                };
                index = layer
            }
            req.equip = equip.map(|(event, id)| (event, id.to_owned()));
            req.task = if lab { Task::Lab } else { Task::Play(index) };
            match Job::launch(&pack_dir(), workshop(), &req, docs) {
                Ok(job) => self.preview = Some(job),
                Err(e) => self.message = e,
            }
        }
        false
    }
}
pub(super) async fn run(mut nav: Nav) {
    let stamp = library::stamp(&pack_dir());
    let request = nav.request.as_ref().unwrap();
    let seed = request.options.seed;
    let start = request.start;
    loop {
        match nav.page.unwrap() {
            Page::World => {
                // A direct asset click takes precedence over the project start.
                nav.focus.get_or_insert(start);
                atlas::edit(seed, &mut nav).await
            }
            Page::Materials => mixer::edit(&mut nav).await,
            Page::Abilities | Page::Events => spells::edit(&mut nav).await,
            _ => studio::edit(&mut nav).await,
        }
        let Some(next) = nav.next.take() else { break };
        if library::stamp(&pack_dir()) != stamp {
            reply(&nav.folder, &Reply::Switch(next));
            break;
        }
        nav.page = Some(next);
        nav.focus = None;
        next_frame().await;
    }
}
