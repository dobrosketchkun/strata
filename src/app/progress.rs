//! Save and exit controls live outside the simulation loop and the prefab picker.
use super::*;
use crate::mine::save::Slot;
use std::path::Path;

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
    slot: Option<Slot>,
    prompt: Option<Prompt>,
    status: String,
}
impl Progress {
    pub fn start(seed: u32) -> (Self, Mine, bool) {
        let mut ui = Self {
            slot: None,
            prompt: None,
            status: "Temporary run".into(),
        };
        if !arg("--no-save") && !arg("--capture") {
            match Slot::open(Path::new("saves"), seed) {
                Ok((slot, game)) => {
                    let resume = game.is_some();
                    ui.status = match (resume, slot.recovered()) {
                        (true, true) => "Recovered backup",
                        (true, false) => "Resumed",
                        _ => "Saves on exit",
                    }
                    .into();
                    ui.slot = Some(slot);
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

    fn save(&mut self, g: &Mine, quit: bool) -> bool {
        if let Some(slot) = &mut self.slot {
            if let Err(e) = slot.save(g) {
                eprintln!("Cannot save expedition {}: {e}", g.seed);
                self.prompt = Some(Prompt::Failed(e.to_string(), quit));
                return false;
            }
            self.status = format!("Saved at tick {}", g.world.tick);
        }
        true
    }

    pub fn header(&mut self, g: &Mine, mouse: V) {
        fit(
            &format!("Seed {}    /    {}", g.seed, self.status),
            Rect::new(293., 63., 376., 32.),
            17,
            if self.slot.is_some() { TEAL } else { AMBER },
        );
        if self.slot.is_some() && button(Rect::new(681., 63., 117., 32.), "Save", false, mouse) {
            self.save(g, false);
        }
        if button(Rect::new(806., 63., 118., 32.), "New run", false, mouse) {
            self.prompt = Some(Prompt::Restart);
        }
    }

    pub fn closing(&mut self, g: &Mine) -> bool {
        self.prompt = None;
        self.save(g, true)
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
                "This discards the current run. The next save replaces its checkpoint.",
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
                    self.save(g, false);
                }
                _ => {}
            }
        }
        Action::Stay
    }

    pub fn restarted(&mut self) {
        if self.slot.is_some() {
            self.status = "Saves on exit".into();
        }
    }

    pub fn pause_hint(&self) -> String {
        format!("Paused    /    {}    /    Click Play", self.status)
    }
}
