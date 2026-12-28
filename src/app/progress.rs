//! Save and exit controls live outside the simulation loop and the prefab picker.
use super::*;
use crate::mine::save::{Slot, Snapshot};
use std::{
    io,
    path::Path,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
};

enum Prompt {
    Unavailable(String),
    Failed(String, bool),
    Restart,
}
pub(super) enum Action {
    Stay,
    Quit,
    Restart,
}
pub(super) struct Progress {
    pub test_start: Option<V>,
    slot: Option<Arc<Mutex<Slot>>>,
    writing: Option<JoinHandle<io::Result<()>>>,
    last_attempt: usize,
    prompt: Option<Prompt>,
    status: String,
}
impl Progress {
    pub fn start(seed: u32) -> (Self, Mine, bool) {
        let root = (!arg("--no-save")
            && !arg("--capture")
            && !WORLD_FAILED.load(std::sync::atomic::Ordering::Relaxed))
        .then_some(Path::new("saves"));
        Self::open(seed, root)
    }

    fn temporary() -> Self {
        Self {
            test_start: None,
            slot: None,
            writing: None,
            last_attempt: 0,
            prompt: None,
            status: "Temporary run".into(),
        }
    }

    pub fn playtest(start: V) -> Self {
        Self {
            test_start: Some(start),
            status: "Playtest".into(),
            ..Self::temporary()
        }
    }

    pub fn revive(&self, g: &mut Mine) {
        match self.test_start {
            Some(start) => g.land(start),
            None => g.home(),
        }
    }

    fn open(seed: u32, root: Option<&Path>) -> (Self, Mine, bool) {
        let mut ui = Self::temporary();
        if let Some(root) = root {
            match Slot::open(root, seed) {
                Ok((slot, game)) => {
                    let resume = game.is_some();
                    ui.status = match (resume, slot.recovered()) {
                        (true, true) => "Recovered backup",
                        (true, false) => "Resumed",
                        _ => "New run",
                    }
                    .into();
                    ui.slot = Some(Arc::new(Mutex::new(slot)));
                    ui.last_attempt = game.as_ref().map_or(0, |g| g.world.tick);
                    return (ui, game.unwrap_or_else(|| Mine::new(seed)), resume);
                }
                Err(e) => {
                    eprintln!("Cannot open expedition {seed}: {e}");
                    ui.prompt = Some(Prompt::Unavailable(e.to_string()));
                }
            }
        }
        (ui, Mine::new(seed), false)
    }

    fn failed(&mut self, e: io::Error, quit: bool) {
        eprintln!("Cannot save expedition: {e}");
        self.status = "Save failed".into();
        self.prompt = Some(Prompt::Failed(e.to_string(), quit));
    }

    fn begin(&mut self, g: &Mine) {
        let Some(slot) = self.slot.clone() else {
            return;
        };
        if self.writing.is_some() {
            return;
        }
        self.last_attempt = g.world.tick;
        let snapshot = Snapshot::capture(g);
        match thread::Builder::new()
            .name("checkpoint".into())
            .spawn(move || {
                slot.lock()
                    .map_err(|_| io::Error::other("Save lock lost"))?
                    .commit(snapshot)
            }) {
            Ok(job) => {
                self.status = "Saving...".into();
                self.writing = Some(job);
            }
            Err(e) => self.failed(e, false),
        }
    }

    fn finish(&mut self) -> io::Result<()> {
        if let Some(job) = self.writing.take() {
            job.join()
                .map_err(|_| io::Error::other("Save worker stopped"))??;
            self.status = format!("Saved at tick {}", self.last_attempt);
        }
        Ok(())
    }

    pub fn poll(&mut self) {
        if self.writing.as_ref().is_some_and(|job| job.is_finished()) {
            if let Err(e) = self.finish() {
                self.failed(e, false);
            }
        }
    }

    pub fn autosave(&mut self, g: &Mine, interval: settings::Autosave) {
        if self.slot.is_some()
            && self.writing.is_none()
            && g.health > 0
            && interval
                .ticks()
                .is_some_and(|dt| g.world.tick.saturating_sub(self.last_attempt) >= dt)
        {
            self.begin(g);
        }
    }

    pub fn header(&mut self, g: &Mine, mouse: V) {
        fit(
            &format!(
                "{}    /    Seed {}    /    {}",
                g.map.layout, g.seed, self.status
            ),
            Rect::new(293., 63., 376., 32.),
            17,
            if self.slot.is_some() { TEAL } else { AMBER },
        );
        if self.test_start.is_some() {
            fit(
                "Changes are temporary",
                Rect::new(681., 63., 243., 32.),
                17,
                DIM,
            );
            return;
        }
        let save = Rect::new(681., 63., 117., 32.);
        let restart = Rect::new(806., 63., 118., 32.);
        if self.writing.is_some() {
            for (r, label) in [(save, "Save"), (restart, "New run")] {
                panel(r, PANEL);
                fit(label, r, 17, DIM);
            }
            return;
        }
        if self.slot.is_some() && button(save, "Save", false, mouse) {
            self.begin(g);
        }
        if button(restart, "New run", false, mouse) {
            self.prompt = Some(Prompt::Restart);
        }
    }

    pub fn closing(&mut self, g: &Mine) -> bool {
        self.prompt = None;
        // The final state supersedes any pending checkpoint, even if that write failed.
        if let Err(e) = self.finish() {
            eprintln!("Earlier save failed: {e}");
        }
        let Some(slot) = &self.slot else { return true };
        let result = slot
            .lock()
            .map_err(|_| io::Error::other("Save lock lost"))
            .and_then(|mut s| s.save(g));
        if let Err(e) = result {
            self.failed(e, true);
            return false;
        }
        true
    }

    pub fn modal(&self) -> bool {
        self.prompt.is_some()
    }

    pub fn dialog(&mut self, g: &Mine, m: V) -> Action {
        let Some(prompt) = self.prompt.as_ref() else {
            return Action::Stay;
        };
        let (title, detail, cancel, confirm) = match prompt {
            Prompt::Unavailable(e) => (
                "Save unavailable",
                e.as_str(),
                "Quit",
                "Play without saving",
            ),
            Prompt::Failed(e, true) => (
                "Could not save before quitting",
                e.as_str(),
                "Go back",
                "Quit without saving",
            ),
            Prompt::Failed(e, false) => ("Could not save", e.as_str(), "Go back", "Try again"),
            Prompt::Restart => (
                "Start this seed again?",
                "The next save, including autosave, replaces this run's checkpoint.",
                "Cancel",
                "Start new run",
            ),
        };
        show_mouse(true);
        draw_rectangle(0., 0., 1152., 716., color(0x060e19).with_alpha(0.74));
        frame(Rect::new(278., 258., 596., 186.));
        fit(title, Rect::new(300., 275., 552., 38.), 24, AMBER);
        fit(detail, Rect::new(300., 321., 552., 32.), 17, LIGHT);
        if button(Rect::new(306., 376., 264., 42.), cancel, false, m)
            || is_key_pressed(KeyCode::Escape)
        {
            if matches!(self.prompt.take(), Some(Prompt::Unavailable(_))) {
                return Action::Quit;
            }
        } else if button(Rect::new(582., 376., 264., 42.), confirm, true, m) {
            match self.prompt.take() {
                Some(Prompt::Restart) => return Action::Restart,
                Some(Prompt::Failed(_, true)) => return Action::Quit,
                Some(Prompt::Failed(_, false)) => {
                    self.begin(g);
                }
                _ => {}
            }
        }
        Action::Stay
    }

    pub fn restarted(&mut self) {
        if self.slot.is_some() {
            self.last_attempt = 0;
            self.status = "New run".into();
        }
    }

    pub fn pause_hint(&self) -> String {
        format!("Paused    /    {}    /    Click Play", self.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use settings::Autosave::*;

    #[test]
    fn playtest_revives_at_custom_start_and_never_writes_progress() {
        let start = START - v(0., 12.);
        let mut g = Mine::playtest(37, worldgen::shared().clone(), start).unwrap();
        let mut progress = Progress::playtest(start);
        g.travel(regions::Region::Caldera);
        assert_ne!(g.pos, start);
        g.health = 0;
        progress.revive(&mut g);
        assert_eq!((g.health, g.pos), (100, start));
        g.world.tick = 14400;
        progress.autosave(&g, TwoMinutes);
        assert!(progress.slot.is_none() && progress.writing.is_none());
        assert!(progress.closing(&g));
    }

    #[test]
    fn autosave_uses_simulated_time_and_close_writes_latest_tick() {
        let dir = tempfile::tempdir().unwrap();
        let (mut ui, mut g, resumed) = Progress::open(37, Some(dir.path()));
        assert!(!resumed && ui.slot.is_some());
        g.world.tick = 7199;
        ui.autosave(&g, TwoMinutes);
        assert!(ui.writing.is_none());
        g.world.tick += 1;
        ui.autosave(&g, Off);
        ui.autosave(&g, FiveMinutes);
        assert!(ui.writing.is_none());
        g.health = 0;
        ui.autosave(&g, TwoMinutes);
        assert!(ui.writing.is_none());
        g.health = 73;
        ui.autosave(&g, TwoMinutes);
        assert!(ui.writing.is_some());
        g.health = 26;
        g.world.tick += 7200;
        ui.autosave(&g, TwoMinutes);
        assert_eq!(ui.last_attempt, 7200);
        assert!(ui.closing(&g));
        drop((ui, g));
        let (mut ui, g, resumed) = Progress::open(37, Some(dir.path()));
        assert!(resumed);
        assert_eq!((g.world.tick, g.health), (14400, 26));
        ui.autosave(&g, TwoMinutes);
        assert!(ui.writing.is_none());
        drop((ui, g));
        // Losing the primary should recover exactly the tick captured before closing.
        std::fs::write(dir.path().join("37.strata"), b"truncated").unwrap();
        let (_, g, resumed) = Progress::open(37, Some(dir.path()));
        assert!(resumed);
        assert_eq!((g.world.tick, g.health), (7200, 73));
    }

    #[test]
    fn failed_worker_can_retry_and_temporary_games_never_save() {
        let dir = tempfile::tempdir().unwrap();
        let (mut ui, mut g, _) = Progress::open(37, Some(dir.path()));
        g.world.tick = 18000;
        let velocity = g.world.p[0].vel;
        g.world.p[0].vel.x = f32::NAN;
        ui.autosave(&g, FiveMinutes);
        while ui.writing.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            ui.poll();
        }
        assert!(matches!(ui.prompt.take(), Some(Prompt::Failed(_, false))));
        assert!(!dir.path().join("37.strata").exists());
        g.world.p[0].vel = velocity;
        ui.autosave(&g, FiveMinutes);
        assert!(ui.writing.is_none());
        ui.begin(&g);
        ui.finish().unwrap();
        assert!(dir.path().join("37.strata").exists());
        ui.restarted();
        assert_eq!(ui.last_attempt, 0);
        let (mut temp, _, _) = Progress::open(37, None);
        temp.autosave(&g, FiveMinutes);
        temp.begin(&g);
        assert!(temp.writing.is_none() && temp.closing(&g));
    }
}
