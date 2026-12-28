//! Shared desktop and benchmark measurements. All durations are milliseconds.
use crate::{engine::profile::Timings, mine::Mine, world::World, Clock, V};
use std::time::Instant;

pub const BUDGET: f64 = 1000. / 60.;
pub const PHASES: [&str; 12] = [
    "Setup",
    "Spatial grid",
    "Density",
    "Forces",
    "Motion",
    "Rigid bodies",
    "Reactions",
    "Streaming",
    "Game & tools",
    "Pixel render",
    "Upload / submit",
    "Other / wait",
];

#[derive(Default, Clone, Copy)]
pub struct Sample {
    pub ms: f64,
    pub sim: f64,
    pub cost: [f64; PHASES.len()],
    pub ticks: usize,
    pub particles: usize,
    pub bodies: usize,
    pub shifts: usize,
    pub dropped: f64,
    pub pending: f64,
}

pub struct Probe {
    start: Instant,
    mark: Instant,
    tick: usize,
    frame: Sample,
}

impl Probe {
    pub fn begin(start: Instant, w: &mut World, timed: bool) -> Self {
        w.timings = timed.then(Timings::default);
        Self {
            start,
            mark: Instant::now(),
            tick: w.tick,
            frame: Sample::default(),
        }
    }
    pub fn streamed(&mut self, before: V, g: &Mine) {
        self.frame.cost[7] += g.stream_ms;
        self.frame.shifts += usize::from(before != g.origin);
    }
    fn split(&mut self) -> f64 {
        let now = Instant::now();
        let ms = (now - self.mark).as_secs_f64() * 1000.;
        self.mark = now;
        ms
    }
    pub fn simulated(&mut self, w: &mut World, clock: &Clock) {
        let elapsed = self.split();
        let sample = &mut self.frame;
        sample.sim = elapsed;
        sample.ticks = w.tick - self.tick;
        sample.particles = w.p.len();
        sample.bodies = w.rigid.parts.len();
        sample.dropped = clock.dropped() * 1000.;
        sample.pending = clock.pending();
        if let Some(t) = w.timings.take() {
            sample.cost[..7].copy_from_slice(&[
                t.setup,
                t.grid,
                t.density,
                t.forces,
                t.integrate,
                t.rigid,
                t.reactions,
            ]);
            sample.cost[8] = (elapsed - t.total() - sample.cost[7]).max(0.);
        }
    }
    pub fn rendered(&mut self) {
        self.frame.cost[9] = self.split();
    }
    pub fn submitted(&mut self) {
        self.frame.cost[10] = self.split();
    }
    pub fn finish(mut self) -> Sample {
        let s = &mut self.frame;
        s.ms = self.start.elapsed().as_secs_f64() * 1000.;
        s.cost[11] = (s.ms - s.sim - s.cost[9] - s.cost[10]).max(0.);
        self.frame
    }
}

#[derive(Default)]
pub struct Stats {
    pub mean: [f64; PHASES.len()],
    pub sim: f64,
    pub elapsed: f64,
    pub ticks: usize,
    pub shifts: usize,
    pub dropped: f64,
    pub over: usize,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}
impl Stats {
    pub fn from_frames<'a>(frames: impl Iterator<Item = &'a Sample>) -> Self {
        let mut s = Self::default();
        let mut times = Vec::with_capacity(frames.size_hint().0);
        for f in frames {
            for (total, cost) in s.mean.iter_mut().zip(f.cost) {
                *total += cost;
            }
            s.sim += f.sim;
            s.elapsed += f.ms;
            s.ticks += f.ticks;
            s.shifts += f.shifts;
            s.dropped += f.dropped;
            s.over += usize::from(f.ms > BUDGET);
            times.push(f.ms);
        }
        let n = times.len();
        if n > 0 {
            s.sim /= n as f64;
            for cost in &mut s.mean {
                *cost /= n as f64;
            }
            times.sort_unstable_by(f64::total_cmp);
            let rank = |p: usize| times[(n * p).div_ceil(100) - 1];
            s.p50 = rank(50);
            s.p95 = rank(95);
            s.p99 = rank(99);
            s.max = times[n - 1];
        }
        s
    }
    pub fn speed(&self) -> f64 {
        self.ticks as f64 * BUDGET / self.elapsed.max(0.001)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backlog_drop_and_pause_are_distinct() {
        let mut clock = Clock::default();
        assert_eq!(clock.due(0.5, false, false), 4);
        assert_eq!(clock.pending(), 8.);
        assert!((clock.dropped() - 0.3).abs() < 1e-9);
        assert_eq!(clock.due(0., false, false), 4);
        assert_eq!(clock.pending(), 4.);
        assert_eq!(clock.dropped(), 0.);
        assert_eq!(clock.due(7., true, false), 0);
        assert_eq!(clock.pending(), 0.);
        assert_eq!(clock.dropped(), 0.);
    }

    #[test]
    fn percentiles_and_speed_use_whole_frames() {
        let frames: Vec<_> = (1..=100)
            .rev()
            .map(|i| Sample {
                ms: i as f64,
                ticks: if i % 2 == 0 { 4 } else { 0 },
                dropped: 0.5,
                ..Default::default()
            })
            .collect();
        let s = Stats::from_frames(frames.iter());
        assert_eq!((s.p50, s.p95, s.p99, s.max), (50., 95., 99., 100.));
        assert_eq!((s.ticks, s.over, s.dropped), (200, 84, 50.));
        assert!((s.speed() - 200. * BUDGET / 5050.).abs() < 1e-9);
        assert_eq!(Stats::from_frames(frames[..1].iter()).p99, 100.);
    }

    #[test]
    fn measured_ticks_accumulate_and_leave_the_same_world() {
        let mut w = crate::scenes::scene(4);
        let mut plain = crate::scenes::scene(4);
        for tank in [&mut w, &mut plain] {
            tank.fill(100, 50, 14, 24, crate::fluid::Kind::Water);
        }
        let mut probe = Probe::begin(Instant::now(), &mut w, true);
        let mut previous = 0.;
        for _ in 0..4 {
            w.advance(None);
            plain.advance(None);
            let total = w.timings.unwrap().total();
            assert!(total > previous);
            previous = total;
        }
        probe.simulated(&mut w, &Clock::default());
        let f = probe.finish();
        assert!(w.timings.is_none());
        assert_eq!(f.ticks, 4);
        assert!(previous <= f.sim && (f.cost.iter().sum::<f64>() - f.ms).abs() < 1e-6);
        assert_eq!(w.p.len(), plain.p.len());
        for (p, q) in w.p.iter().zip(plain.p) {
            assert_eq!((p.p, p.vel), (q.p, q.vel));
        }
    }
}
