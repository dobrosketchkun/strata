use strata_engine::{v, Kind, World, WorldOptions, AIR, WALL};

#[test]
fn a_closed_gate_stops_water_until_the_host_opens_it() {
    for tile_size in [None, Some((12, 8))] {
        let mut w = World::with_options(
            (48, 48),
            9,
            WorldOptions {
                tile_size,
                ..Default::default()
            },
        );
        w.rect(0, 24, 48, 3, WALL);
        w.rebuild();
        w.fill(18, 10, 12, 10, Kind::Water);
        let count = w.p.len();
        for _ in 0..60 {
            w.advance(None);
        }
        assert!(w.p.iter().all(|p| p.p.y < 24.));
        w.rect(17, 24, 14, 3, AIR);
        w.rebuild();
        for _ in 0..90 {
            w.advance(None);
        }
        assert_eq!(w.p.len(), count);
        assert!(w.p.iter().any(|p| p.p.y > 40.));
    }
}

#[test]
#[should_panic(expected = "terrain tiles must divide the world")]
fn partial_tiles_cannot_silently_drop_colliders() {
    World::with_options(
        (48, 48),
        9,
        WorldOptions {
            tile_size: Some((17, 8)),
            ..Default::default()
        },
    );
}

#[test]
fn partial_neighbor_buckets_include_the_bottom_right_pixel() {
    for width in 20..30 {
        for height in 20..30 {
            let mut world = World::new((width, height), 7);
            world.add(v(width as f32 - 0.6, height as f32 - 0.6), Kind::Water);
            world.advance(None);
            assert!(world.p[0].p.is_finite());
        }
    }
}
