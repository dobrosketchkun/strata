use crate::{
    checks::run,
    fluid::{Kind::*, Particle},
    mine::*,
    scenes::scene,
    solids::{Piece, Pose},
    world::{Tool::*, World},
    *,
};
fn total(w: &World) -> usize {
    w.cells.iter().filter(|&&c| c != AIR).count()
        + w.p.len()
        + w.rigid.parts.values().map(|b| b.cells.len()).sum::<usize>()
}
#[test]
fn light_gates_hold_then_release_each_material() {
    let mut w = scene(20);
    assert!(w.p.iter().all(|q| w.at(cell(q.p)) == AIR));
    run(&mut w, 120);
    assert!(w.p.iter().all(|q| q.kind == Water || q.p.y < 95.));
    for x in [56, 160, 264] {
        w.cut(center((x, 87)), 9., Erase);
    }
    run(&mut w, 60);
    for kind in [Lava, Glow, Elixir] {
        assert!(
            w.p.iter().any(|q| q.kind == kind && q.p.y > 103.),
            "{kind:?}"
        );
    }
}

#[test]
fn mechanisms_respond_to_particle_load() {
    for n in [17, 18] {
        let mut w = scene(n);
        assert_eq!(w.rigid.parts.len(), 1);
        let h = *w.rigid.parts.keys().next().unwrap();
        let charge = std::mem::take(&mut w.p);
        run(&mut w, 180);
        assert!(w.rigid.pose(h).angle.abs() < 0.001);

        w.p = charge;
        run(&mut w, 240);
        let loaded = w.rigid.pose(h);
        if n == 17 {
            assert!(loaded.spin < -1.);
        } else {
            assert!(loaded.angle > 0.08);
        }

        // Swap the charge to the other side without resetting the mechanism.
        w.p.clear();
        if n == 17 {
            w.fill(188, 12, 114, 32, Water);
        } else {
            w.fill(218, 118, 58, 41, Steam);
        }
        run(&mut w, 360);
        let reversed = w.rigid.pose(h);
        if n == 17 {
            assert!(reversed.spin > 0.5, "{reversed:?}");
        } else {
            assert!(reversed.spin < -0.01, "{reversed:?}");
        }
    }
}

#[test]
fn mechanisms_only_keep_the_pinned_fragment_on_the_axle() {
    let mut w = scene(17);
    w.p.clear();
    let axle = v(160.5, 106.5);
    w.cut(axle + V::X * 35., 4., Erase);
    assert!(w.rigid.parts.len() > 1);
    run(&mut w, 60);
    let mut pinned = w.rigid.parts.iter().filter(|(_, p)| p.pivot.is_some());
    let (&h, part) = pinned.next().unwrap();
    assert!(pinned.next().is_none());
    let pose = w.rigid.pose(h);
    let pivot = pose.pos + pose.rotate(center(part.pivot.unwrap()) - part.origin);
    assert!(pivot.distance(axle) < 0.1);
    w.cut(axle, 5., Chisel);
    assert!(w.rigid.parts.values().all(|p| p.pivot.is_none()));
}
#[test]
fn unsupported_and_wall_slide() {
    let mut w = scene(4);
    for i in 0..4 {
        w.p.push(Particle::new(
            v(50., 50.) + xy((i / 2, i % 2)) * 1.077,
            Sand,
            0.,
        ))
    }
    run(&mut w, 30);
    assert!(w.p.iter().all(|q| q.p.y > 60.));
    w.p.clear();
    for x in [99, 120] {
        w.rect(x, 0, 1, 180, ROCK)
    }
    w.rebuild();
    for x in [100.51, 119.49, 110.] {
        w.p.push(Particle::new(v(x, 22.), Sand, 0.))
    }
    run(&mut w, 60);
    assert!(w.p.iter().all(|q| (q.p.y - w.p[2].p.y).abs() < 0.01));
    w.p.clear();
    for x in [100.3, 119.7] {
        for i in 0..50 {
            w.add(v(x, 115. + i as f32 * 1.1), Sand)
        }
    }
    run(&mut w, 180);
    assert!(w.p.iter().all(|q| q.p.y > 160.))
}
#[test]
fn fracture_conserves_material() {
    for (stone, p) in [(false, v(50., 100.)), (true, v(30., 160.))] {
        let mut w = scene(1);
        let count = total(&w);
        w.cut(p, 9., Blast);
        assert_eq!(total(&w), count);
        assert!(w.rigid.parts.values().any(|piece| piece.stone == stone));
        assert!(w.p.iter().any(|q| q.tag == if stone { 2 } else { 1 }));
        run(&mut w, 35)
    }
    let mut w = scene(4);
    w.rect(0, 100, 40, 5, ROCK);
    w.rebuild();
    w.cut(v(20., 102.), 7., Chisel);
    assert_eq!(total(&w), 200);
    assert!(w
        .rigid
        .parts
        .values()
        .any(|b| b.stone && b.cells.contains(&(39, 102))))
}
#[test]
fn repeated_rotated_cuts() {
    let mut w = scene(1);
    w.cut(v(50., 100.), 9., Erase);
    assert!(w.rigid.parts.is_empty());
    w.cut(v(270., 100.), 9., Erase);
    assert_eq!(w.rigid.parts.len(), 1);
    run(&mut w, 15);
    let h = *w.rigid.parts.keys().next().unwrap();
    let mut s = w.rigid.pose(h);
    s.angle = 0.15;
    let body = w.rigid.remove(h);
    let o = body.origin;
    w.rigid.insert(body, s);
    w.cut(s.pos + s.rotate(center((162, 62)) - o), 11., Erase);
    assert_eq!(w.rigid.parts.len(), 2);
    for (&h, b) in &w.rigid.parts {
        let t = w.rigid.pose(h);
        for &c in &b.cells {
            assert!(
                (s.pos + s.rotate(center(c) - o)).distance(t.pos + t.rotate(center(c) - b.origin))
                    < 0.001
            )
        }
    }
}
#[test]
fn impact() {
    let mut w = scene(4);
    let b = Piece::new(
        (20..60)
            .flat_map(|x| (100..108).map(move |y| (x, y)))
            .collect(),
        false,
    );
    let s = Pose {
        pos: b.origin,
        vel: v(0., 90.),
        ..Default::default()
    };
    let h = w.rigid.insert(b, s);
    run(&mut w, 55);
    assert!(!w.rigid.parts.contains_key(&h) && !w.p.is_empty());
    assert_eq!(total(&w), 320)
}
#[test]
fn thermal() {
    let mut w = scene(4);
    w.params[0] = 0.;
    for (i, (a, b)) in [
        (Oil, Fire),
        (Water, Fire),
        (Gas, Fire),
        (Lava, Water),
        (Lava, Snow),
    ]
    .into_iter()
    .enumerate()
    {
        let p = v(40. + i as f32 * 50., 70.);
        w.add(p, a);
        w.add(p + V::X, b)
    }
    let before: Vec<_> = w.p.iter().map(|q| q.kind).collect();
    run(&mut w, 1);
    assert!(w.p.iter().map(|q| q.kind).eq(before));
    run(&mut w, 29);
    assert_eq!(
        (w.p[0].kind, w.p[3].kind, w.p[4].kind, w.p[7].kind),
        (Burning, Smoke, Fire, Steam)
    );
    assert!(matches!(w.p[9].kind, Water | Steam));
    let mut w = scene(4);
    w.rect(60, 110, 5, 70, WOOD);
    w.rebuild();
    w.fill(52, 160, 8, 15, Lava);
    run(&mut w, 30);
    assert_eq!(w.cells.iter().filter(|&&m| m == WOOD).count(), 350);
    run(&mut w, 100);
    assert!(w.cells.iter().filter(|&&m| m == WOOD).count() < 350)
}
#[test]
fn gas_retention() {
    let mut w = scene(4);
    w.rect(0, 50, 320, 1, ROCK);
    w.rebuild();
    w.add(v(100., 95.), Smoke);
    w.add(v(210., 100.), Steam);
    w.add(v(150., 100.), Gas);
    run(&mut w, 360);
    assert!(w.p[0].kind == Smoke && w.p[0].life > 15. && (51.0..53.).contains(&w.p[0].p.y));
    assert!(w.p[1].kind == Steam && w.p[2].kind == Gas && w.p[2].p.y < 62.);
    w.p[1].life = 0.01;
    run(&mut w, 1);
    assert_eq!(w.p[1].kind, Water)
}
#[test]
fn smoke_in_flight() {
    let mut g = Mine::new(37);
    let original = g.origin;
    g.wildlife = Default::default();
    g.world.rigid = solids::Rigid::new(SIZE, TERRAIN_OPTIONS.player_half);
    g.world.cells.fill(0);
    g.world.p.clear();
    g.world.rect(80, 18, 35, 3, WOOD);
    g.world.rebuild();
    g.hover = true;
    for i in 0..12 {
        g.world.add(v(125. + 3. * i as f32, 12.) - original, Smoke)
    }
    g.world.add(v(97., 22.), Smoke);
    g.world.add(v(140., 0.6), Smoke);
    for q in &mut g.world.p {
        q.vel.y = -14.;
        q.life = 30.
    }
    for _ in 0..90 {
        g.advance(Input::default())
    }
    assert_eq!(g.world.p.len(), 13);
    assert!((21.0..24.).contains(&g.world.p[12].p.y));
    assert!(g.world.p[..12].iter().all(|q| q.p.y + g.origin.y < -3.));
    for _ in 0..165 {
        g.advance(Input {
            lift: true,
            ..Default::default()
        })
    }
    assert!(g.origin.y < original.y);
    assert_eq!(
        g.world
            .p
            .iter()
            .filter(|q| q.kind == Smoke && (q.p.y + g.origin.y) < -35.)
            .count(),
        13
    )
}
#[test]
fn streaming_beam() {
    let mut g = Mine::new(37);
    g.wildlife = Default::default();
    g.world.rigid = solids::Rigid::new(SIZE, TERRAIN_OPTIONS.player_half);
    g.world.cells.fill(0);
    g.world.p.clear();
    let (x, y) = cell(g.pos - g.origin);
    g.world.rect(0, y + 9, SIZE.0, 5, ROCK);
    g.world.rect(x + 21, y - 86, 15, 13, ROCK);
    g.world.rect(x + 26, y - 73, 3, 42, WOOD);
    g.world.rect(x + 21, y - 31, 50, 4, WOOD);
    g.world.rebuild();
    g.world.cut(xy((x + 27, y - 53)), 10., Blast);
    let beam = |g: &Mine| {
        *g.world
            .rigid
            .parts
            .iter()
            .max_by_key(|(_, b)| b.cells.len())
            .unwrap()
            .0
    };
    let h = beam(&g);
    let mut state = g.world.rigid.pose(h);
    let piece = g.world.rigid.remove(h);
    assert!(piece.cells.len() >= 200);
    state.spin = 0.35;
    g.world.rigid.insert(piece, state);
    g.hover = true;
    for _ in 0..15 {
        g.advance(Input::default())
    }
    let before = g.world.rigid.pose(beam(&g));
    assert!(before.vel.y > 0. && before.angle.abs() > 0.001);
    assert!(g.shift((0, -2)) && g.shift((90, 50)) && g.shift(HOME));
    let h = beam(&g);
    let after = g.world.rigid.pose(h);
    assert!(
        before.pos.distance(after.pos) < 0.001
            && (before.angle - after.angle).abs() < 1e-6
            && before.vel.distance(after.vel) < 1e-5
            && (before.spin - after.spin).abs() < 1e-6,
        "before {before:?} after {after:?}"
    );
    for _ in 0..100 {
        g.advance(Input::default());
    }
    let h = beam(&g);
    assert!(g.world.rigid.parts[&h].cells.len() >= 200);
    let s = g.world.rigid.pose(h);
    assert!((-11.0..9.).contains(&(s.pos.y - y as f32)));
    let mut c = view::Canvas::new(VIEW);
    view::mine_frame(&g, &mut c, &view::Canvas::background(37), g.pos + V::X);
    let pixel =
        s.pos + s.rotate(center((x + 46, y - 29)) - g.world.rigid.parts[&h].origin) + g.origin
            - g.viewport();
    assert_eq!(c.inspect(cell(pixel)).0, "Timber");
    g.pos = s.pos + g.origin - v(0., 20.);
    g.hover = false;
    for _ in 0..55 {
        g.advance(Input::default())
    }
    assert!(
        g.grounded && g.pos.y - g.origin.y < y as f32 + 8.,
        "player {:?} grounded {} beam {:?}",
        g.pos - g.origin,
        g.grounded,
        g.world.rigid.pose(h)
    );
    g.shoot(s.pos + g.origin + v(0., 12.));
    assert!(!g.world.rigid.parts.contains_key(&h));
    assert!(g.world.rigid.parts[&beam(&g)].cells.len() > 30)
}
#[test]
#[ignore = "30 simulated minutes"]
fn soak() {
    let mut w = scene(4);
    w.rect(114, 32, 8, 138, ROCK);
    w.rect(198, 32, 8, 138, ROCK);
    w.rect(114, 162, 92, 8, ROCK);
    w.rebuild();
    let outline = w.cells.clone();
    w.fill(124, 130, 72, 30, Sand);
    run(&mut w, 90);
    w.fill(124, 40, 72, 85, Water);
    run(&mut w, 3600);
    let second = w.p.len();
    w.fill(136, 7, 48, 24, Sand);
    for minute in 1..=30 {
        run(&mut w, 3600);
        let grains = &w.p[second..];
        assert!(
            outline == w.cells
                && grains.iter().all(|q| q.p.y > 100.)
                && grains.iter().filter(|q| q.p.y > 120.).count() > grains.len() / 2
        );
        println!("Minute {minute} passed")
    }
}
#[test]
fn zoom_keeps_focus_and_pixel_inspection() {
    let mut g = Mine::new(37);
    let bg = view::Canvas::background(37);
    let focus = g.camera.round();
    let origin = g.origin;
    let target = v(218., 80.);
    for (wheel, expected) in [
        (-1., Zoom::Wide),
        (1., Zoom::Medium),
        (1., Zoom::Close),
        (1., Zoom::Close),
        (-1., Zoom::Medium),
        (-1., Zoom::Wide),
    ] {
        g.zoom = g.zoom.step(wheel);
        assert_eq!(g.zoom, expected);
        let mut canvas = view::Canvas::new(g.zoom.size());
        view::mine_frame(&g, &mut canvas, &bg, target);
        assert_eq!(g.viewport() + g.zoom.pixel(xy(DISPLAY) * 0.5), focus);
        let cursor = xy(DISPLAY) * 0.5 + (target + V::splat(0.5) - focus) * g.zoom.scale() as f32;
        let pixel = g.zoom.pixel(cursor);
        assert_eq!(cell(g.viewport() + pixel), cell(target));
        assert_eq!(canvas.inspect(cell(pixel)).0, "Water");
        assert_eq!(g.origin, origin);
    }
}
#[test]
fn inspection_and_seeded_reload() {
    let mut g = Mine::new(37);
    let mut canvas = view::Canvas::new(VIEW);
    let bg = view::Canvas::background(37);
    let target = v(220., 81.);
    view::mine_frame(&g, &mut canvas, &bg, target);
    for (c, name) in [
        ((210, 89), "Timber"),
        ((218, 80), "Water"),
        ((99, 64), "Sand"),
        ((144, 87), "Miner"),
        ((144, 96), "Stone"),
        ((144, 77), "Air"),
    ] {
        assert_eq!(canvas.inspect(cell(xy(c) - g.viewport())).0, name);
    }
    g.shoot(target);
    for _ in 0..120 {
        g.advance(Input::default());
    }
    view::mine_frame(&g, &mut canvas, &bg, target);
    assert!(g.world.p.iter().any(|q| {
        let pos = q.p + g.origin;
        let screen = pos - g.viewport();
        q.kind == Water
            && pos.x > 162.
            && pos.x < 208.
            && pos.y > 70.
            && point_in(screen, xy(VIEW))
            && canvas.inspect(cell(screen)).0 == "Water"
    }));
    for k in [(-541, 234), (14003, -900)] {
        let a = terrain::generate(37, k);
        let b = terrain::generate(37, k);
        assert!(a.cells == b.cells && a.p.len() == b.p.len());
        assert!(a
            .p
            .iter()
            .zip(b.p)
            .all(|(a, b)| a.kind == b.kind && a.p == b.p && a.life == b.life))
    }
}

#[test]
fn terrain_cache_survives_edits_and_immediate_backtracking() {
    let mut g = Mine::new(37);
    let mut view = view::Canvas::new(VIEW);
    let bg = view::Canvas::background(37);
    let edge = (7, 14);
    g.world.set(edge, WALL);
    let seam = v(160., 120.) - g.origin;
    g.world
        .rect(seam.x as i32 - 20, seam.y as i32 - 20, 40, 40, ROCK);
    g.world.rebuild();
    view::mine_frame(&g, &mut view, &bg, START);
    g.world.cut(seam, 8., Blast);
    let original = g.world.cells.clone();
    for anchor in [(HOME.0 + 1, HOME.1 + 1), HOME] {
        assert!(g.shift(anchor));
        // Verify every static particle collider, including the four chunks
        // cut by the same blast, against the live terrain.
        let mut solid = vec![false; g.world.cells.len()];
        for b in &g.world.boxes {
            let (x, y) = cell(b.p - b.half);
            let (right, bottom) = cell(b.p + b.half);
            for row in y..bottom {
                for col in x..right {
                    solid[(row * SIZE.0 + col) as usize] = true;
                }
            }
        }
        assert!(solid
            .iter()
            .zip(&g.world.cells)
            .all(|(s, m)| *s == (*m != AIR)));
        g.camera += v(-12., 8.);
        let mut fresh = view::Canvas::new(VIEW);
        view::mine_frame(&g, &mut view, &bg, START);
        view::mine_frame(&g, &mut fresh, &bg, START);
        assert!(fresh.rgb == view.rgb);
    }
    assert_eq!(g.world.at(edge), WALL);
    assert!(original == g.world.cells);
}
#[test]
fn full_field_kit_and_lab_palette() {
    use crate::scenes::{BRUSH, FIELD_TOOLS, PAGES};
    for material in fluid::KINDS {
        let tool = BRUSH.iter().position(|&t| t == Pour(material)).unwrap();
        assert!(PAGES.iter().any(|page| page.contains(&tool)));
        assert!(FIELD_TOOLS.contains(&tool));
    }
    let mut tools = FIELD_TOOLS;
    tools.sort_unstable();
    assert!(tools.into_iter().eq(0..BRUSH.len()));
}
#[test]
fn pack_brush_inspection_heat_and_reactions() {
    let pack = engine::materials::registry();
    for (i, m) in pack.extras().iter().enumerate() {
        let k = scenes::BRUSH.len() + i;
        assert!(scenes::material_page(scenes::tool_page(k)).contains(&k));
        let mut w = scene(4);
        let tool = scenes::brush(k);
        assert_eq!(tool, Pour(m.kind));
        w.paint(v(140., 90.), 5., tool);
        assert!(!w.p.is_empty());
        let mut canvas = view::Canvas::new(w.size);
        canvas.render(&w, (0, 0), (0, 0), None);
        assert_eq!(canvas.inspect(cell(w.p[0].p)).0, m.name);
    }
    let get = |id| pack.get(id).unwrap();
    let mut w = scene(4);
    w.add(v(50., 55.), get("MoonInk"));
    w.p[0].exposure = 0.42;
    w.add(v(70., 55.), get("Wax"));
    w.p[1].exposure = 0.4;
    w.advance(None);
    assert_eq!(
        (w.p[0].kind, w.p[1].kind),
        (get("DreamMist"), get("WaxMelt"))
    );
    w.add(v(71., 55.), Water);
    w.add(v(90., 55.), get("MoonDust"));
    w.add(v(91., 55.), Water);
    let mut solver = fluid::Solver::new(w.size, false);
    solver.react(&mut w.p, 1);
    assert_eq!(w.p[1].kind, get("Wax"));
    assert_eq!((w.p[3].kind, w.p[4].kind), (get("MoonInk"), get("MoonInk")));
}

#[test]
fn wilds_heat_and_field_travel() {
    for (material, product) in [(Mud, Sand), (Resin, Burning), (Brine, Salt)] {
        let mut world = scene(4);
        let mut q = Particle::new(v(30., 40.), material, 0.);
        q.exposure = 0.81;
        world.p.push(q);
        world.advance(None);
        assert_eq!(world.p[0].kind, product);
    }
    let mut g = Mine::new(37);
    let wall = cell(g.pos - g.origin - V::Y * 5.);
    g.world.set(wall, WALL);
    g.world.rebuild();
    g.travel(regions::Region::Caldera);
    g.home();
    assert!(!g.solid(g.pos));
    assert_eq!(g.world.at(wall), WALL);
}
#[test]
fn region_routes_and_returns() {
    use crate::regions::{Region::*, REGIONS};
    for seed in [37, 119] {
        let mut g = Mine::new(seed);
        for region in REGIONS {
            g.travel(region);
            assert!(!g.blocked && !g.solid(g.pos), "{region:?} seed {seed}");
            assert_eq!(g.pos, region.site());
            println!("{region:?} seed {seed}, {} particles", g.world.p.len());
            if region == Pines {
                for x in 0..SIZE.0 {
                    assert_eq!(g.world.at((x, 10)), AIR)
                }
            }
            if matches!(region, Rime | Bloom | Caldera) {
                for &kind in region.deposits() {
                    assert!(
                        g.world.p.iter().any(|q| q.kind == kind),
                        "{region:?} missing {kind:?}"
                    );
                }
            }
            for _ in 0..3 {
                g.advance(Input::default())
            }
            assert_eq!(g.health, 100);
        }
        g.home();
        assert_eq!(g.pos, START);
    }
}
#[test]
fn atomic_capacity_refusal() {
    let mut g = Mine::new(37);
    let retained = Particle::new(g.pos - g.origin, Water, 0.);
    // All particles must stay in the overlap so none can free space on unload.
    g.world.p = vec![retained; crate::fluid::LIMIT];
    let before = g.world.cells.clone();
    let old = g.origin;
    let refused = solids::DIR
        .into_iter()
        .map(|(i, j)| (HOME.0 + i, HOME.1 + j))
        .find(|&anchor| {
            keys(anchor)
                .any(|k| !keys(HOME).any(|old| old == k) && !terrain::generate(37, k).p.is_empty())
        })
        .unwrap();
    assert!(!g.shift(refused));
    assert_eq!(g.origin, old);
    assert_eq!(g.world.p.len(), crate::fluid::LIMIT);
    assert!(g.world.cells == before);
}
fn near_prop(g: &Mine, pos: V) -> solids::Handle {
    let r = &g.world.rigid;
    *r.parts
        .iter()
        .find(|(h, b)| b.prop.is_some() && (r.pose(**h).pos + g.origin).distance(pos) < 3.)
        .expect("expected prop")
        .0
}
#[test]
fn loose_crate_and_kick_reach() {
    let mut g = Mine::new(37);
    let crate_pos = v(131., 91.);
    let h = near_prop(&g, crate_pos);
    assert!(!g.kick(v(192., 90.)));
    let block = cell(v(139., 91.) - g.origin);
    g.world.rect(block.0, block.1 - 6, 1, 11, ROCK);
    assert!(!g.kick(crate_pos));
    g.world.rect(block.0, block.1 - 6, 1, 11, AIR);
    assert!(g.kick(crate_pos));
    let s = g.world.rigid.pose(h);
    assert!(s.vel.x < -20. && s.vel.y < 0.);
    assert!(g.world.blasts.is_empty());
    for _ in 0..18 {
        g.advance(Input::default());
    }
    assert!((g.world.rigid.pose(h).pos + g.origin).x < 121.);
}
#[test]
fn chain_fatigue_and_restoration() {
    let mut g = Mine::new(37);
    let pos = v(181.5, 71.);
    let h = near_prop(&g, pos);
    g.pos = pos - v(11., -4.);
    g.hover = true;
    g.advance(Input {
        kick: Some(pos),
        ..Default::default()
    });
    for _ in 0..20 {
        g.advance(Input::default());
    }
    let at = g.world.rigid.pose(h).pos + g.origin;
    assert!(at.x > pos.x + 3.);
    assert!(g.shift((0, -2)) && g.shift((100, -100)) && g.shift(HOME));
    let h = near_prop(&g, at);
    let chain = g.world.rigid.parts[&h].prop.unwrap().chain().unwrap();
    assert_eq!(chain.links, 2);
    assert_eq!(chain.anchor + g.origin, v(181.5, 40.5));
    for _ in 0..100 {
        g.advance(Input::default());
    }
    let s = g.world.rigid.pose(h);
    let anchor = g.world.rigid.parts[&h]
        .prop
        .unwrap()
        .chain()
        .unwrap()
        .anchor;
    assert_eq!(anchor + g.origin, v(181.5, 40.5));
    assert!((s.pos + s.rotate(props::HOOK)).distance(anchor) < chain.length + 1.);
    for left in [1, 0] {
        let at = g.world.rigid.pose(h).pos + g.origin;
        g.pos = at - v(11., -4.);
        g.advance(Input {
            kick: Some(at),
            ..Default::default()
        });
        assert_eq!(
            g.world.rigid.parts[&h]
                .prop
                .unwrap()
                .chain()
                .map_or(0, |c| c.links),
            left
        );
        for _ in 0..19 {
            g.advance(Input::default());
        }
    }
    assert!(g.world.rigid.parts[&h].prop.unwrap().chain().is_none());
}
#[test]
fn impact_keg() {
    let mut g = Mine::new(37);
    let keg = v(192., 90.);
    let h = near_prop(&g, keg);
    for _ in 0..90 {
        g.advance(Input::default());
    }
    assert!(!g.world.rigid.parts[&h].prop.unwrap().armed());
    assert!(g.world.blasts.is_empty());
    g.pos = v(181., 94.);
    g.advance(Input {
        kick: Some(keg),
        ..Default::default()
    });
    assert!(g.world.rigid.parts[&h].prop.unwrap().armed());
    assert!(g.world.blasts.is_empty());
    let p = g.world.rigid.pose(h).pos + g.origin;
    assert!(g.shift((22, -22)) && g.shift(HOME));
    let h = near_prop(&g, p);
    assert!(g.world.rigid.parts[&h].prop.unwrap().armed());
    let mut frames = 0;
    while g.world.blasts.is_empty() && frames < 120 {
        g.advance(Input::default());
        frames += 1;
    }
    assert!((3..120).contains(&frames), "detonation at tick {frames}");
    assert_eq!(g.world.blasts.len(), 1);
    assert!(!g.world.rigid.parts.contains_key(&h));
    assert_eq!(g.world.at(cell(v(208., 86.) - g.origin)), AIR);
    assert!(g.shift((-90, 300)) && g.shift(HOME));
    assert!(g.world.rigid.parts.iter().all(|(&id, b)| !matches!(
        b.prop,
        Some(props::Prop::Keg { .. })
    ) || (g.world.rigid.pose(id).pos + g.origin)
        .distance(keg)
        > 12.))
}
