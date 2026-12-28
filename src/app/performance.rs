use super::*;
use crate::perf::{Probe, Sample, Stats, BUDGET, PHASES};
use std::{collections::VecDeque, time::Instant};

const HISTORY: usize = 132;
const RED: u32 = 0xff8273;

pub(super) struct Monitor {
    pub lighting: bool,
    open: bool,
    held: bool,
    rect: Rect,
    bounds: Rect,
    drag: Option<V>,
    frames: VecDeque<Sample>,
}

impl Monitor {
    pub fn new(bounds: Rect) -> Self {
        Self {
            lighting: true,
            open: arg("--profile"),
            held: false,
            rect: Rect::new(bounds.x + 14., bounds.y + 10., 296., 528.),
            bounds,
            drag: None,
            frames: VecDeque::with_capacity(HISTORY),
        }
    }
    pub fn slide(&mut self, mouse: V) {
        if !self.open || !is_mouse_button_down(MouseButton::Left) {
            self.drag = None;
            return;
        }
        let title = Rect::new(self.rect.x, self.rect.y, 150., 42.);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.drag = title
                .contains(mouse)
                .then(|| mouse - v(self.rect.x, self.rect.y));
        }
        if let Some(offset) = self.drag {
            let min = v(self.bounds.x, self.bounds.y);
            let max = min + v(self.bounds.w - self.rect.w, self.bounds.h - self.rect.h);
            let pos = (mouse - offset).round().clamp(min, max);
            self.rect.x = pos.x;
            self.rect.y = pos.y;
        }
    }
    pub fn toggle(&mut self, r: Rect, mouse: V) {
        if face(r, self.open, mouse) {
            self.open = !self.open;
            self.clear();
        }
        let ink = if self.open { TEAL } else { LIGHT };
        for (i, h) in [5., 12., 8.].into_iter().enumerate() {
            panel(
                Rect::new(r.x + 7. + 4. * i as f32, r.y + r.h * 0.5 + 6. - h, 3., h),
                ink,
            );
        }
        fit(
            &format!("{} fps", get_fps()),
            Rect::new(r.x + 19., r.y, r.w - 20., r.h),
            16,
            ink,
        );
    }
    pub fn covers(&self, mouse: V) -> bool {
        self.open && (self.drag.is_some() || self.rect.contains(mouse))
    }
    pub fn clear(&mut self) {
        self.frames.clear();
        self.held = false;
    }
    pub fn begin(&self, start: Instant, w: &mut world::World, running: bool) -> Option<Probe> {
        (self.open && !self.held && running).then(|| Probe::begin(start, w, true))
    }
    pub fn record(&mut self, probe: Option<Probe>) {
        if let Some(probe) = probe {
            let f = probe.finish();
            if !self.held {
                if self.frames.len() == HISTORY {
                    self.frames.pop_front();
                }
                self.frames.push_back(f);
            }
        }
    }
    pub fn draw(&mut self, w: &world::World, chunks: Option<usize>, mouse: V, running: bool) {
        if !self.open {
            return;
        }
        let x = self.rect.x + 16.;
        let y = self.rect.y;
        frame(self.rect);
        for i in 0..3 {
            for j in 0..2 {
                panel(
                    Rect::new(x - 8. + 4. * j as f32, y + 17. + 5. * i as f32, 2., 2.),
                    DIM,
                );
            }
        }
        text("Performance", x + 6., y + 12., 20, LIGHT);
        text("Dynamic lighting", x, y + 495., 16, LIGHT);
        if button(
            Rect::new(x + 180., y + 490., 84., 26.),
            if self.lighting { "On" } else { "Off" },
            self.lighting,
            mouse,
        ) {
            self.lighting = !self.lighting;
            self.clear();
        }
        if button(
            Rect::new(x + 137., y + 10., 62., 26.),
            if self.held { "Live" } else { "Hold" },
            self.held,
            mouse,
        ) {
            self.held = !self.held;
        }
        if button(
            Rect::new(x + 204., y + 10., 60., 26.),
            "Reset",
            false,
            mouse,
        ) {
            self.clear();
        }
        let mut s = Stats::from_frames(self.frames.iter());
        let n = self.frames.len();
        let speed = s.speed();
        let mode = if self.held {
            "Held"
        } else if !running {
            "Paused"
        } else {
            "Live"
        };
        text(&format!("{mode}   /   {n} frames"), x, y + 45., 15, DIM);
        fit(
            &if n == 0 {
                "--".into()
            } else {
                format!("{speed:.2}x sim")
            },
            Rect::new(x + 176., y + 41., 88., 24.),
            17,
            if speed < 0.96 && n > 0 { AMBER } else { TEAL },
        );
        // A 60 Hz budget guide stays visible when a single long frame spikes.
        let top = y + 69.;
        let bottom = top + 50.;
        let scale = 50. / (s.max as f32).clamp(33.34, 100.);
        panel(Rect::new(x, top, 264., 50.), DARK);
        for (i, f) in self.frames.iter().enumerate() {
            let h = (f.ms as f32 * scale).clamp(1., 50.);
            panel(
                Rect::new(x + 2. * (HISTORY - n + i) as f32, bottom - h, 2., h),
                if f.dropped > 0. {
                    RED
                } else if f.ms > BUDGET + 0.5 {
                    AMBER
                } else {
                    0x318d86
                },
            );
        }
        panel(
            Rect::new(x, bottom - BUDGET as f32 * scale, 264., 1.),
            LIGHT,
        );
        let index = ((mouse.x - x) / 2.) as usize;
        let selected = index
            .checked_sub(HISTORY - n)
            .and_then(|i| self.frames.get(i))
            .filter(|_| Rect::new(x, top, 264., 50.).contains(mouse));
        let caption = if let Some(f) = selected {
            panel(Rect::new(x + index as f32 * 2., top, 2., 50.), LIGHT);
            s.sim = f.sim;
            s.mean = f.cost;
            s.shifts = f.shifts;
            s.dropped = f.dropped;
            format!("Frame   {:.2} ms     /     {} ticks", f.ms, f.ticks)
        } else {
            format!(
                "p95 {:.1}    p99 {:.1}    max {:.1} ms",
                s.p95, s.p99, s.max
            )
        };
        fit(&caption, Rect::new(x, y + 120., 264., 24.), 16, LIGHT);

        let sample = selected.or(self.frames.back());
        let particles = sample.map_or(w.p.len(), |f| f.particles);
        let bodies = sample.map_or(w.rigid.parts.len(), |f| f.bodies);
        let count = if let Some(k) = chunks {
            format!("{k} chunks   /   {} shifts", s.shifts)
        } else {
            "Matter Lab".into()
        };
        text(&count, x, y + 150., 15, DIM);
        text(&format!("{bodies} bodies"), x + 180., y + 150., 15, LIGHT);
        let load = particles as f32 / fluid::LIMIT as f32;
        let ink = if load > 0.9 { AMBER } else { TEAL };
        text(
            &format!("Particles   {particles} / {}", fluid::LIMIT),
            x,
            y + 172.,
            15,
            LIGHT,
        );
        panel(Rect::new(x + 183., y + 178., 81., 6.), LINE);
        panel(Rect::new(x + 183., y + 178., 81. * load, 6.), ink);
        let backlog = sample.map_or(0, |f| f.pending.floor() as usize);
        text(
            &format!("Queued {backlog}     Dropped {:.0} ms", s.dropped),
            x,
            y + 194.,
            15,
            if s.dropped > 0. { RED } else { DIM },
        );
        panel(Rect::new(x, y + 218., 264., 1.), LINE);
        text(
            if selected.is_some() {
                "Selected frame"
            } else {
                "Mean per frame"
            },
            x,
            y + 225.,
            15,
            DIM,
        );
        fit(
            &format!("Sim {:.2} ms", s.sim),
            Rect::new(x + 155., y + 221., 110., 24.),
            16,
            TEAL,
        );
        for (i, (&name, ms)) in PHASES.iter().zip(s.mean).enumerate() {
            let row = y + 248. + 20. * i as f32;
            let ink = match i {
                9.. => 0x83bfff,
                7 => AMBER,
                _ => TEAL,
            };
            text(name, x, row, 15, LIGHT);
            panel(Rect::new(x + 120., row + 5., 84., 5.), LINE);
            panel(
                Rect::new(x + 120., row + 5., 84. * (ms / BUDGET).min(1.) as f32, 5.),
                ink,
            );
            fit(
                &format!("{ms:.2}"),
                Rect::new(x + 208., row - 3., 56., 21.),
                15,
                if ms > BUDGET { RED } else { LIGHT },
            );
        }
    }
}
