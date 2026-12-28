// Interleave two identical, single-threaded tanks. A small particle count exercises
// every solver pass without measuring thread scheduling or presentation noise.
fn overhead() {
    const BATCH: usize = 96;
    let mut worlds = [World::new((32, 32), 37), World::new((32, 32), 37)];
    for w in &mut worlds {
        w.fill(8, 10, 4, 4, Water);
    }
    let clock = Clock::default();
    let mut runs = Vec::new();
    for i in 0..65 {
        let mut times = [0.; 2];
        for k in [i % 2, 1 - i % 2] {
            let w = &mut worlds[k];
            let start = Instant::now();
            for _ in 0..BATCH {
                let mut probe = (k == 1).then(|| Probe::begin(Instant::now(), w, true));
                w.advance(None);
                if let Some(p) = &mut probe {
                    p.simulated(w, &clock);
                    p.rendered();
                    p.submitted();
                }
                std::hint::black_box(probe.map(Probe::finish));
            }
            times[k] = start.elapsed().as_secs_f64() * 1e6 / BATCH as f64;
        }
        if i > 0 {
            runs.push(times[1] - times[0]);
        }
    }
    runs.sort_unstable_by(f64::total_cmp);
    println!("Paired timing overhead (16 water particles, 64 alternating pairs of {BATCH} ticks, no UI): median {:+.2} us/tick, middle half {:+.2} to {:+.2} us/tick",
        (runs[31]+runs[32])/2.,runs[15],runs[47]);
}

use super::*;
use crate::perf::{Probe, Sample, Stats, BUDGET, PHASES};
use std::time::{Duration, Instant};

// A dam break in open sky keeps travel and combat out of this sample.
fn flood(seed: u32) -> Mine {
    let mut g = Mine::new(seed);
    assert!(g.shift((HOME.0, -20)));
    g.pos = g.origin + v(360., 270.);
    g.camera = g.pos - v(0., 13.);
    g.hover = true;
    g.grace = 2000;
    let w = &mut g.world;
    w.rect(178, 360, 364, 5, WALL);
    w.rect(178, 148, 5, 214, WALL);
    w.rect(537, 148, 5, 214, WALL);
    w.rect(320, 148, 5, 212, WALL);
    w.rebuild();
    w.fill(185, 170, 133, 188, Water);
    for _ in 0..30 {
        g.advance(Input::default());
    }
    g.world.rect(320, 255, 5, 105, AIR);
    g.world.rebuild();
    g
}

pub fn benchmark(seed: u32) {
    if app::arg("--save") {
        return checkpoints(seed);
    }
    if app::arg("--stream") {
        return stream(seed);
    }
    if app::arg("--overhead") {
        return overhead();
    }
    let paced = app::arg("--paced");
    let timed = !app::arg("--unprofiled");
    let workers = rayon::current_num_threads();
    println!(
        "Expedition seed {seed}, {workers} workers, {}-{}, {} | {} | phase timers {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        if paced {
            "60 Hz target with catch-up and sleep"
        } else {
            "one tick per frame, uncapped CPU"
        },
        if timed { "on" } else { "off" }
    );
    let mut g = Mine::new(seed);
    let bg = view::Canvas::background(seed);
    let mut canvas = view::Canvas::new(VIEW);
    let at = START + v(-344., -401.);
    let origin = cell(at / xy((terrain::CW, terrain::CH)));
    assert!(g.shift((origin.0 - GRID.0 / 2, origin.1 - GRID.1 / 2)));
    g.pos = at;
    g.camera = at - v(0., 13.);
    g.hover = true;
    g.grace = 2000;
    g.world.cut(at - g.origin - V::Y * 5., 12., Blast);
    for _ in 0..60 {
        g.advance(Input::default());
    }
    for (phase, ticks) in [
        ("idle", 120),
        ("blast", 240),
        ("flight", 360),
        ("flood", 180),
    ] {
        if phase == "flood" {
            g = flood(seed);
        }
        let mut clock = Clock::default();
        let mut samples = Vec::with_capacity(ticks);
        let mut target = g.pos;
        let mut i = 0;
        let mut dt = 1. / 60.;
        while i < ticks {
            let start = Instant::now();
            let mut probe = Probe::begin(start, &mut g.world, timed);
            let due = if paced {
                clock.due(dt, false, false)
            } else {
                1
            };
            for _ in 0..due.min(ticks - i) {
                let before = g.origin;
                let direction = if phase == "flight" {
                    v(-0.8, -0.6)
                } else {
                    V::from_angle(i as f32 * 0.06)
                };
                target = g.pos + direction * 80.;
                g.advance(Input {
                    aim: matches!(phase, "blast" | "flight").then_some(target),
                    fly: (phase == "flight").then_some(target),
                    ..Default::default()
                });
                probe.streamed(before, &g);
                i += 1;
            }
            probe.simulated(&mut g.world, &clock);
            view::mine_frame(&g, &mut canvas, &bg, target);
            std::hint::black_box(&canvas.rgb);
            probe.rendered();
            if paced {
                std::thread::sleep(
                    Duration::from_secs_f64(1. / 60.).saturating_sub(start.elapsed()),
                );
            }
            let sample = probe.finish();
            dt = sample.ms / 1000.;
            samples.push(sample);
        }
        let s = Stats::from_frames(samples.iter());
        let n = samples.len();
        let busy = samples
            .iter()
            .filter(|f| f.sim + f.cost[9] > BUDGET)
            .count();
        println!("{phase}  {} particles, {} bodies, {} chunks, {} shifts | sim {:.2} draw {:.2} ms | p50 {:.2} p95 {:.2} p99 {:.2} max {:.2} ms | {busy}/{n} CPU over 16.67 ms",
            g.world.p.len(),g.world.rigid.parts.len(),g.active_chunks(),s.shifts,s.sim,s.mean[9],s.p50,s.p95,s.p99,s.max);
        println!(
            "  {:.2}s simulated / {:.2}s wall = {:.3}x | {:.1} ms dropped",
            s.ticks as f64 / 60.,
            s.elapsed / 1000.,
            s.speed(),
            s.dropped
        );
        if timed {
            for (name, ms) in PHASES.iter().zip(s.mean).take(9) {
                print!("  {name} {ms:.3}");
            }
            println!(" ms/frame");
            if s.shifts > 0 {
                let peak = samples
                    .iter()
                    .filter(|f| f.shifts > 0)
                    .map(|f| f.cost[7])
                    .fold(0., f64::max);
                println!("  peak streaming on a shift frame {peak:.2} ms");
            }
        }
    }
}

// Measure the work left on the caller separately from the writer's job.
// Each scenario has its own throwaway slot, including the backup rotation.
fn checkpoints(seed: u32) {
    use crate::mine::save::{Slot, Snapshot};
    for name in ["flood", "explored"] {
        let g = if name == "flood" {
            flood(seed)
        } else {
            let mut g = Mine::new(seed);
            for step in 1..=120 {
                assert!(g.shift((HOME.0 + step, HOME.1)));
            }
            g.pos = g.origin + xy(SIZE) * 0.5;
            g.camera = g.pos;
            g
        };
        let root = tempfile::tempdir().unwrap();
        let (mut slot, _) = Slot::open(root.path(), seed).unwrap();
        slot.save(&g).unwrap();
        let mut samples = Vec::new();
        for _ in 0..100 {
            let start = Instant::now();
            let snapshot = Snapshot::capture(&g);
            samples.push(Sample {
                ms: start.elapsed().as_secs_f64() * 1000.,
                ..Default::default()
            });
            std::hint::black_box(snapshot);
        }
        let timing = Stats::from_frames(samples.iter());
        let mut commits = [0.; 3];
        for ms in &mut commits {
            let snapshot = Snapshot::capture(&g);
            let start = Instant::now();
            slot.commit(snapshot).unwrap();
            *ms = start.elapsed().as_secs_f64() * 1000.;
        }
        commits.sort_unstable_by(f64::total_cmp);
        println!("{name} seed {seed}, {} active particles | snapshot p50 {:.3} p95 {:.3} p99 {:.3} ms | verified commit median {:.1} ms",
            g.world.p.len(), timing.p50, timing.p95, timing.p99, commits[1]);
    }
}

// Drive the real camera streaming path at one pixel per tick. Leave physics
// and rendering idle so collisions cannot change which boundaries we cross.
fn stream(seed: u32) {
    let mut g = Mine::new(seed);
    let start = g.origin + xy(SIZE) * 0.5;
    let width = terrain::CW;
    let distance = 48 * width;
    println!(
        "Chunk streaming only, seed {seed}, {} workers",
        rayon::current_num_threads()
    );
    for phase in ["explore", "return", "reverse"] {
        let mut crossings = vec![];
        let mut steady = vec![];
        for i in 1..=distance {
            let x = match phase {
                "explore" => i,
                "return" => distance - i,
                _ => width - (i % (2 * width) - width).abs(),
            };
            g.camera = start + V::X * x as f32;
            let before = g.origin;
            let t = Instant::now();
            g.center();
            let sample = Sample {
                ms: t.elapsed().as_secs_f64() * 1000.,
                ..Default::default()
            };
            assert!(!g.blocked);
            if g.origin == before {
                steady.push(sample);
            } else {
                crossings.push(sample);
            }
        }
        assert_eq!(crossings.len(), 48);
        let moving = Stats::from_frames(crossings.iter());
        let other = Stats::from_frames(steady.iter());
        println!("{phase} {} crossings | p50 {:.3} p95 {:.3} max {:.3} ms | other ticks max {:.3} ms | total {:.1} ms",
            crossings.len(),moving.p50,moving.p95,moving.max,other.max,moving.elapsed+other.elapsed);
    }
}
