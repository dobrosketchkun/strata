//! Keep a small, scrollable history across multi-tick render frames.
use super::*;
use crate::engine::{Event, Fuel};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Log {
    pub open: bool,
    rows: VecDeque<(usize, String, u32)>,
    scroll: usize,
}

impl Log {
    pub fn clear(&mut self) {
        self.rows.clear();
        self.scroll = 0;
    }
    pub fn record(&mut self, w: &world::World) {
        if w.tick == 1 {
            self.clear()
        }
        let mut ignitions = 0;
        let mut created = 0;
        for e in w.events() {
            let (label, ink) = match e {
                Event::Created { id } => {
                    created += 1;
                    if created > 1 {
                        continue;
                    }
                    (format!("Created #{}", id.get()), DIM)
                }
                Event::Collision { a, b, speed, .. } => {
                    if *speed < 4. {
                        continue;
                    }
                    let other = b.map_or_else(|| "world".to_owned(), |id| format!("#{}", id.get()));
                    (
                        format!("#{} hit {other}  ·  {speed:.0} px/s", a.get()),
                        LIGHT,
                    )
                }
                Event::AxleReleased { id } => (format!("Released axle #{}", id.get()), TEAL),
                Event::Blast { radius, .. } => (format!("Blast · radius {radius:.0}"), AMBER),
                Event::Fractured { id, fragments, .. } => (
                    format!("#{} broke  ·  {} parts", id.get(), fragments.len()),
                    AMBER,
                ),
                Event::Removed { id } => (format!("Removed #{}", id.get()), DIM),
                Event::Ignited { fuel, .. } => {
                    ignitions += 1;
                    if ignitions > 1 {
                        continue;
                    }
                    let name = match fuel {
                        Fuel::Timber => "Timber",
                        Fuel::Particle(k) => fluid::NAMES[*k as usize],
                    };
                    (format!("{name} ignited"), AMBER)
                }
            };
            self.push(w.tick, label, ink);
        }
        if created > 1 {
            self.push(w.tick, format!("{} other bodies created", created - 1), DIM)
        }
        if ignitions > 1 {
            self.push(w.tick, format!("{} other ignitions", ignitions - 1), AMBER)
        }
    }
    fn push(&mut self, tick: usize, label: String, ink: u32) {
        if self.rows.len() == 128 {
            self.rows.pop_back();
        }
        self.rows.push_front((tick, label, ink));
        if self.scroll > 0 {
            self.scroll = (self.scroll + 1).min(self.rows.len().saturating_sub(5))
        }
    }
    pub fn panel(&mut self, tick: usize, m: V, wheel: f32) {
        text("Event log", 1012., 30., 23, LIGHT);
        fit(
            &format!("Tick {tick}"),
            Rect::new(1122., 29., 113., 26.),
            16,
            TEAL,
        );
        let max = self.rows.len().saturating_sub(5);
        if arrow(Rect::new(1151., 71., 36., 34.), false, m) {
            self.scroll = self.scroll.saturating_sub(1)
        }
        if arrow(Rect::new(1194., 71., 36., 34.), true, m) {
            self.scroll = (self.scroll + 1).min(max)
        }
        if Rect::new(996., 16., 250., 301.).contains(m) {
            self.scroll = (self.scroll as i32 - wheel as i32).clamp(0, max as i32) as usize;
        }
        if self.rows.is_empty() {
            fit(
                "Waiting for events",
                Rect::new(1008., 180., 226., 34.),
                16,
                DIM,
            );
        }
        for (i, (t, label, ink)) in self.rows.iter().skip(self.scroll).take(5).enumerate() {
            let y = 119. + 38. * i as f32;
            panel(Rect::new(1008., y, 226., 34.), DARK);
            fit(&t.to_string(), Rect::new(1008., y, 48., 34.), 14, DIM);
            fit(label, Rect::new(1056., y, 178., 34.), 16, *ink);
        }
    }
}
