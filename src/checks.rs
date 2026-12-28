use crate::{
    fluid::Kind::*,
    mine::*,
    scenes::scene,
    world::{Tool::*, World},
    *,
};
pub fn run(w: &mut World, n: usize) {
    for _ in 0..n {
        w.advance(None);
        assert!(!w.overflow);
        assert!(w
            .p
            .iter()
            .all(|q| point_in(q.p, xy(w.size)) && q.vel.is_finite()));
    }
}
pub fn scenes() {
    for n in 1..=scenes::EXPERIMENTS.len() {
        let mut w = scene(n);
        let original = w.cells.clone();
        match n {
            7 => w.fill(32, 138, 12, 5, Spore),
            8 => w.fill(26, 150, 10, 10, Fire),
            10 => w.fill(201, 84, 18, 12, Etch),
            11 => w.fill(25, 132, 24, 10, Frost),
            _ => {}
        }
        let start = std::time::Instant::now();
        run(&mut w, 90);
        if n == 2 {
            w.cut(v(112., 140.), 17., Blast)
        }
        run(&mut w, 150);
        let count = |m| w.p.iter().filter(|q| q.kind == m).count();
        println!(
            "scene {n}: {} particles, {} bodies, {:.0} ticks/s",
            w.p.len(),
            w.rigid.parts.len(),
            240. / start.elapsed().as_secs_f32()
        );
        match n {
            5 => assert!(count(Burning) > 0 && count(Smoke) > 0),
            7 => assert!(w.p.iter().filter(|q| q.kind == Gel && q.p.x < 155.).count() > 100),
            8 => assert!(count(Spark) < 1400),
            9 => assert!(
                w.p.iter()
                    .filter(|q| q.kind == Float)
                    .map(|q| q.p.y)
                    .sum::<f32>()
                    < 30. * count(Float) as f32
            ),
            10 => assert!(w.cells != original, "etchant did not breach the shelf"),
            11 => assert!(count(Snow) > 0),
            13 => {
                assert!(w.cells == original);
                assert!(w.p.iter().all(|q| q.p.y < 162.
                    && ((42.0..118.).contains(&q.p.x) || (202.0..278.).contains(&q.p.x))))
            }
            _ => {}
        }
    }
}
pub fn benchmark(seed: u32) {
    use std::time::Instant;
    let mut g = Mine::new(seed);
    let bg = view::Canvas::background(seed);
    let mut canvas = view::Canvas::new(VIEW);
    let at = START + v(-344., -401.);
    let origin = cell((at / xy((terrain::CW, terrain::CH))).floor());
    assert!(g.shift((origin.0 - GRID.0 / 2, origin.1 - GRID.1 / 2)));
    g.pos = at;
    g.camera = at - v(0., 13.);
    g.hover = true;
    g.grace = 2000;
    g.world.cut(at - g.origin - V::Y * 5., 12., Blast);
    for _ in 0..60 {
        g.advance(Input::default());
    }
    for (phase, n) in [("idle", 120), ("blast", 240), ("flight", 360)] {
        let (mut sim, mut render, mut shifts) = (0., 0., 0);
        let mut samples = Vec::new();
        let mut over = 0;
        for i in 0..n {
            let before = g.origin;
            let direction = if phase == "flight" {
                v(-0.8, -0.6)
            } else {
                V::from_angle(i as f32 * 0.06)
            };
            let target = g.pos + direction * 80.;
            let start = Instant::now();
            g.advance(Input {
                aim: (phase != "idle").then_some(target),
                fly: (phase == "flight").then_some(target),
                ..Default::default()
            });
            let step = start.elapsed().as_secs_f64() * 1000.;
            shifts += usize::from(before != g.origin);
            view::mine_frame(&g, &mut canvas, &bg, target);
            std::hint::black_box(&canvas.rgb);
            let frame = start.elapsed().as_secs_f64() * 1000.;
            samples.push(frame);
            sim += step;
            render += frame - step;
            over += usize::from(frame > 1000. / 60.);
        }
        samples.sort_by(f64::total_cmp);
        println!("{phase}  {} particles, {} bodies, {shifts} shifts | sim {:.2} draw {:.2} ms | p50 {:.2} p95 {:.2} p99 {:.2} max {:.2} ms | {over}/{n} over 16.67 ms",
            g.world.p.len(),g.world.rigid.parts.len(),sim/n as f64, render/n as f64,samples[n/2],samples[n*95/100],samples[n*99/100],samples[n-1]);
    }
}
pub fn expedition() {
    let mut g = Mine::new(37);
    assert!(!g.solid(START));
    for _ in 0..16 {
        g.advance(Input {
            axis: 1.,
            ..Default::default()
        })
    }
    assert!(g.pos.x > 153. && g.grounded);
    for _ in 0..28 {
        g.advance(Input {
            lift: true,
            ..Default::default()
        })
    }
    assert!(g.pos.y < 80.);
    for _ in 0..54 {
        g.advance(Input {
            down: true,
            ..Default::default()
        })
    }
    assert!(g.grounded);
    g.home();
    g.shoot(v(220., 81.));
    assert_eq!(g.world.at(cell(v(208., 84.) - g.origin)), AIR);
    for _ in 0..120 {
        g.advance(Input::default())
    }
    assert!(g.world.p.iter().any(|q| q.kind == Water
        && (162.0..208.).contains(&(q.p + g.origin).x)
        && (q.p + g.origin).y > 70.));
    let before = g.world.cells.clone();
    let count = g.world.p.len();
    let bodies = g.world.rigid.parts.len();
    for a in [(1, 0), (5, -9), (-22, 500), (-5, -9), HOME] {
        assert!(g.shift(a))
    }
    assert!(g.world.cells == before);
    assert_eq!(count, g.world.p.len());
    assert_eq!(bodies, g.world.rigid.parts.len());
    let mut margin = V::splat(f32::INFINITY);
    let mut shifts = 0;
    let start = std::time::Instant::now();
    g.grace = 4 * 195;
    for dir in [V::X, -V::Y, -V::X, V::Y] {
        for _ in 0..195 {
            let t = g.pos + dir * 44.;
            let origin = g.origin;
            g.advance(Input {
                fly: Some(t),
                aim: Some(t),
                ..Default::default()
            });
            assert!(!g.solid(g.pos));
            shifts += usize::from(origin != g.origin);
            let border = g.viewport() - g.origin;
            let far = xy(SIZE) - border - xy(VIEW);
            margin = margin.min(border).min(far);
            assert!(!g.blocked && margin.min_element() >= 110.);
            assert!(g.world.p.iter().all(|q| point_in(q.p, xy(SIZE))))
        }
    }
    assert!(shifts > 0);
    println!(
        "Flight passed with {shifts} window shifts, minimum margins {margin:?}, {:.0} ticks/s",
        780. / start.elapsed().as_secs_f32()
    );
}
#[test]
fn all_scenes() {
    scenes()
}
#[test]
fn travel() {
    expedition()
}
#[test]
fn fixed_time() {
    for fps in [20, 30, 60, 144] {
        let mut c = Clock::default();
        assert_eq!(
            (0..fps)
                .map(|_| c.due(1. / fps as f64, false, false))
                .sum::<usize>(),
            60
        );
        assert_eq!(c.due(9., true, true), 1);
        assert_eq!(c.due(9., false, false), 4)
    }
}
#[test]
fn chemical_pairs() {
    let mut w = scene(4);
    for (i, (a, b, m)) in [
        (Sand, Elixir, Ore),
        (Ore, Fire, Gold),
        (Water, Frost, Snow),
        (Spore, Water, Gel),
        (Gel, Lava, Gas),
        (Float, Water, Sand),
        (Frost, Fire, Water),
        (Lava, Frost, Sand),
        (Etch, Water, Water),
        (Spark, Water, Sand),
        (Salt, Water, Brine),
        (Snow, Brine, Water),
        (Ash, Water, Mud),
        (Glow, Oil, Spark),
    ]
    .into_iter()
    .enumerate()
    {
        let p = v(20. + i as f32 * 8., 60.);
        w.add(p, a);
        w.add(p + V::X, b);
        let mut solver = fluid::Solver::new(w.size, false);
        solver.react(&mut w.p, 0);
        assert_eq!(w.p[i * 2].kind, m)
    }
}
#[test]
fn inert() {
    let mut w = scene(4);
    w.wall((90, 114), (140, 114), 4);
    let mask = w.cells.clone();
    for action in [Blast, Chisel] {
        w.cut(v(112., 110.), 9., action)
    }
    w.fill(97, 95, 34, 14, Etch);
    run(&mut w, 120);
    assert!(w.cells == mask && w.p.iter().all(|q| q.kind == Etch));
    w.cut(v(112., 110.), 9., Erase);
    assert!(w.cells != mask)
}
#[cfg(test)]
fn percentile(mut a: Vec<f32>, q: f32) -> f32 {
    a.sort_by(f32::total_cmp);
    a[(a.len() as f32 * q) as usize]
}
#[test]
fn tanks() {
    let mut w = scene(12);
    let before = w.cells.clone();
    run(&mut w, 120);
    let start = w.p.len();
    for x in [56, 216] {
        w.fill(x, 14, 46, 18, Sand)
    }
    run(&mut w, 600);
    assert!(before == w.cells);
    for a in w.p[start..].chunks((w.p.len() - start) / 2) {
        assert!(percentile(a.iter().map(|q| q.p.y).collect(), 0.05) > 120.)
    }
}
#[test]
fn snow() {
    let mut w = scene(12);
    run(&mut w, 180);
    for q in &mut w.p {
        if q.kind == Water && (224.0..=254.).contains(&q.p.x) && (126.0..137.).contains(&q.p.y) {
            q.kind = Snow
        }
    }
    w.fill(62, 40, 30, 11, Snow);
    run(&mut w, 600);
    for left in [true, false] {
        let samples = |m| {
            w.p.iter()
                .filter(|q| q.kind == m && (q.p.x < 160.) == left)
                .map(|q| q.p.y)
                .collect()
        };
        let surface = percentile(samples(Water), 0.02);
        assert!((percentile(samples(Snow), 0.5) - surface).abs() < 6.);
        assert!(percentile(samples(Snow), 0.9) < surface + 10.)
    }
}
