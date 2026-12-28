//! Local preferences are separate from experiments, Workshop files and checkpoints.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Autosave {
    Off,
    #[default]
    TwoMinutes,
    FiveMinutes,
}

impl Autosave {
    pub fn ticks(self) -> Option<usize> {
        match self {
            Self::Off => None,
            Self::TwoMinutes => Some(2 * 60 * 60),
            Self::FiveMinutes => Some(5 * 60 * 60),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Options {
    pub lighting: bool,
    pub reverse_wheel: bool,
    pub start_paused: bool,
    pub brush: u8,
    pub zoom: Zoom,
    pub experiment: usize,
    pub autosave: Autosave,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            lighting: true,
            reverse_wheel: false,
            start_paused: false,
            brush: 9,
            zoom: Zoom::Wide,
            experiment: 1,
            autosave: Autosave::default(),
        }
    }
}
impl Options {
    fn load(path: &Path) -> io::Result<Self> {
        let mut values: Self = serde_json::from_slice(&fs::read(path)?)?;
        values.brush = values.brush.clamp(1, 26);
        values.experiment = values.experiment.clamp(1, EXPERIMENTS.len());
        Ok(values)
    }
    fn save(self, path: &Path) -> io::Result<()> {
        let folder = path.parent().unwrap();
        fs::create_dir_all(folder)?;
        let mut temp = NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(&mut temp, &self)?;
        temp.flush()?;
        temp.persist(path)?;
        Ok(())
    }
    pub fn wheel(self, delta: f32) -> f32 {
        if self.reverse_wheel {
            -delta
        } else {
            delta
        }
    }
}

pub(super) struct Settings {
    pub live: Options,
    last: Options,
    draft: Option<Options>,
    lab: bool,
    path: PathBuf,
    temporary: bool,
    failed: bool,
}
impl Settings {
    pub fn new(lab: bool) -> Self {
        let path = Path::new("settings").join(if lab { "lab.json" } else { "expedition.json" });
        let live = Options::load(&path).unwrap_or_else(|err| {
            if err.kind() != io::ErrorKind::NotFound {
                eprintln!("Reading {}: {err}", path.display());
            }
            Options::default()
        });
        Self {
            live,
            last: live,
            draft: arg("--settings").then_some(live),
            lab,
            path,
            temporary: arg("--capture") || arg("--studio-task"),
            failed: false,
        }
    }
    pub fn playtest() -> Self {
        Self {
            temporary: true,
            draft: None,
            ..Self::new(false)
        }
    }
    pub fn open(&self) -> bool {
        self.draft.is_some()
    }
    pub fn show_zoom(&mut self, zoom: Zoom) {
        if let Some(draft) = &mut self.draft {
            draft.zoom = zoom;
        }
    }
    pub fn sync(&mut self) {
        if self.live != self.last && !self.temporary {
            self.last = self.live;
            self.failed = match self.live.save(&self.path) {
                Ok(()) => false,
                Err(e) => {
                    eprintln!("Saving {}: {e}", self.path.display());
                    true
                }
            };
        }
    }
    pub fn gear(&mut self, r: Rect, m: V) {
        if face(r, false, m) {
            self.draft = Some(self.live);
        }
        let x = r.x + 9.;
        let y = (r.y + r.h * 0.5).round();
        let ink = if self.failed {
            AMBER
        } else if r.contains(m) {
            TEAL
        } else {
            LIGHT
        };
        for (row, knob) in [5., 13., 8.].into_iter().enumerate() {
            let h = y + row as f32 * 6. - 6.;
            panel(Rect::new(x, h - 1., 18., 2.), ink);
            panel(Rect::new(x + knob - 3., h - 3., 6., 6.), PANEL);
            panel(Rect::new(x + knob - 2., h - 2., 4., 4.), ink);
        }
    }
    /// The caller suspends input and stepping until the panel closes.
    pub fn dialog(&mut self, size: V, m: V) -> bool {
        show_mouse(true);
        draw_rectangle(0., 0., size.x, size.y, color(0x06101c).with_alpha(0.75));
        let x = size.x * 0.5 - 244.;
        let height = if self.lab { 390. } else { 439. };
        let y = ((size.y - height) * 0.5).floor();
        frame(Rect::new(x, y, 488., height));
        logo(x + 24., y + 21.);
        text("Settings", x + 74., y + 21., 26, LIGHT);
        let title = if self.lab { "MATTER LAB" } else { "EXPEDITION" };
        text(title, x + 358., y + 28., 15, TEAL);
        panel(Rect::new(x + 24., y + 70., 440., 1.), LINE);
        let draft = self.draft.as_mut().unwrap();
        for (i, (label, option, off, on)) in [
            ("Dynamic lighting", &mut draft.lighting, "Off", "On"),
            (
                if self.lab {
                    "Brush wheel"
                } else {
                    "Zoom wheel"
                },
                &mut draft.reverse_wheel,
                "Normal",
                "Reverse",
            ),
            ("Start paused", &mut draft.start_paused, "Off", "On"),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 86. + i as f32 * 49.;
            text(label, x + 25., top + 8., 18, LIGHT);
            for (value, title, left) in [(false, off, 244.), (true, on, 357.)] {
                if button(
                    Rect::new(x + left, top, 107., 35.),
                    title,
                    *option == value,
                    m,
                ) {
                    *option = value;
                }
            }
        }
        let top = y + 233.;
        if self.lab {
            text("Brush size", x + 25., top + 8., 18, LIGHT);
            text(&draft.brush.to_string(), x + 205., top + 8., 18, TEAL);
            let mut brush = draft.brush as f32;
            slider(x + 250., top + 18., 206., &mut brush, (1., 26.), m);
            draft.brush = brush.round() as u8;
        } else {
            text("Camera zoom", x + 25., top + 8., 18, LIGHT);
            for (i, (title, z)) in [
                ("Wide", Zoom::Wide),
                ("Mid", Zoom::Medium),
                ("Close", Zoom::Close),
            ]
            .into_iter()
            .enumerate()
            {
                if button(
                    Rect::new(x + 244. + i as f32 * 75., top, 70., 35.),
                    title,
                    draft.zoom == z,
                    m,
                ) {
                    draft.zoom = z;
                }
            }
            text("Autosave", x + 25., top + 57., 18, LIGHT);
            for (i, (title, interval)) in [
                ("Off", Autosave::Off),
                ("2 min", Autosave::TwoMinutes),
                ("5 min", Autosave::FiveMinutes),
            ]
            .into_iter()
            .enumerate()
            {
                if button(
                    Rect::new(x + 244. + i as f32 * 75., top + 49., 70., 35.),
                    title,
                    draft.autosave == interval,
                    m,
                ) {
                    draft.autosave = interval;
                }
            }
        }
        let y = y + height - 390.;
        let note = if self.failed {
            "Could not save settings. Check folder permissions."
        } else if self.lab {
            "The Lab remembers your last experiment."
        } else {
            "Resuming a run restores its saved camera zoom."
        };
        text(
            note,
            x + 25.,
            y + 285.,
            16,
            if self.failed { AMBER } else { DIM },
        );
        panel(Rect::new(x + 24., y + 316., 440., 1.), LINE);
        if button(
            Rect::new(x + 24., y + 332., 110., 37.),
            "Defaults",
            false,
            m,
        ) {
            *draft = Options {
                experiment: self.live.experiment,
                ..Default::default()
            };
        }
        if button(Rect::new(x + 232., y + 332., 106., 37.), "Cancel", false, m)
            || is_key_pressed(KeyCode::Escape)
        {
            self.draft = None;
        } else if button(Rect::new(x + 346., y + 332., 118., 37.), "Apply", true, m) {
            self.live = self.draft.take().unwrap();
            self.sync();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_round_trip_and_replace_only_the_chosen_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings/lab.json");
        let other = dir.path().join("settings/expedition.json");
        let mut prefs = Options {
            lighting: false,
            start_paused: true,
            reverse_wheel: true,
            brush: 21,
            zoom: Zoom::Medium,
            experiment: 7,
            autosave: Autosave::FiveMinutes,
        };
        prefs.save(&path).unwrap();
        Options::default().save(&other).unwrap();
        assert_eq!(Options::load(&path).unwrap(), prefs);
        assert_eq!(prefs.wheel(-2.), 2.);
        prefs.brush = 18;
        prefs.save(&path).unwrap();
        assert_eq!(Options::load(&path).unwrap(), prefs);
        assert_eq!(Options::load(&other).unwrap(), Options::default());
    }
    #[test]
    fn defaults_and_limits_for_older_or_broken_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.json");
        fs::write(&path, r#"{"brush":255,"experiment":0}"#).unwrap();
        let prefs = Options::load(&path).unwrap();
        assert_eq!(prefs.autosave, Autosave::TwoMinutes);
        assert_eq!(
            (prefs.brush, prefs.experiment, prefs.lighting),
            (26, 1, true)
        );
        fs::write(&path, "bad").unwrap();
        assert!(Options::load(&path).is_err());
    }
}
