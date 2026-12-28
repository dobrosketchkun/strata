//! A complete headless host. Drain a reservoir by erasing its bottom gate.
use strata_engine::{Kind, World, AIR, WALL};

fn main() {
    let mut world = World::new((96, 64), 37);
    world.rect(0, 32, 96, 3, WALL);
    world.fill(10, 5, 76, 25, Kind::Water);
    world.rebuild();
    for tick in 0..=180 {
        if tick == 60 {
            world.rect(39, 32, 18, 3, AIR);
            world.rebuild();
        }
        if tick % 30 == 0 {
            let drained = world.p.iter().filter(|p| p.p.y > 35.).count();
            println!("Tick {tick:3}   Lower tank {drained:4} / {}", world.p.len());
        }
        if tick != 180 {
            world.advance(None);
        }
    }
}
