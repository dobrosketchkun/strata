//! A separate process owns the pack so the normal regression suite stays on classic.
use strata::{cell, fluid::Kind, mine::Mine, worldgen, AIR, WOOD};
#[test]
fn amber_stills_and_encounters_stream_once() {
    let root = tempfile::tempdir().unwrap();
    worldgen::load(root.path(), Some("amber"), 37).unwrap();
    let map = worldgen::active();
    let amber = map.at(490);
    assert_eq!(amber.id, "Amber");
    assert_eq!(map.at(700).id, "Rime");
    let mut g = Mine::new(37);
    g.visit(amber);
    assert_eq!(g.pos, amber.site);
    assert!(!g.solid(g.pos));
    let relative = |g: &Mine, x, y| cell(amber.site + strata::v(x, y) - g.origin);
    let wall = relative(&g, -103., -22.);
    assert_eq!(g.world.at(wall), WOOD);
    let resin = relative(&g, -85., -22.);
    assert!(g
        .world
        .p
        .iter()
        .any(|p| cell(p.p) == resin && p.kind == Kind::Resin));
    let count = |g: &Mine| {
        g.wildlife
            .mobs
            .iter()
            .filter(|m| m.profile().id == "Eye" && cell(m.pos) == relative(g, 108., -71.))
            .count()
    };
    assert_eq!(count(&g), 1);
    g.world.set(wall, AIR);
    g.visit(map.at(-520));
    g.visit(amber);
    assert_eq!(g.world.at(wall), AIR);
    assert_eq!(count(&g), 1);
}
