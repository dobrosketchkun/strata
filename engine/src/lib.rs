//! Headless particle, terrain and rigid-body simulation.
//!
//! Coordinates are measured in pixels. Call [World::advance] once per 60 Hz tick.
//!
//! ```
//! use strata_engine::{Kind, World, WALL};
//!
//! let mut world = World::new((96, 64), 7);
//! world.rect(0, 60, 96, 4, WALL);
//! world.rebuild();
//! world.fill(20, 5, 12, 8, Kind::Sand);
//! world.advance(None);
//! assert_eq!(world.tick, 1);
//! ```
pub mod blueprint;
pub mod events;
pub use events::{Command, Event, Fuel, ObjectId};
pub mod fluid;
pub mod materials;
pub mod prefab;
pub mod profile;
pub mod props;
pub mod script;
pub mod solids;
pub mod world;
pub use fluid::Kind;
pub use glam::{vec2 as v, Vec2 as V};
pub use world::{Tool, World, WorldOptions};
pub type Cell = (i32, i32);
pub fn xy((x, y): Cell) -> V {
    v(x as f32, y as f32)
}
pub fn cell(p: V) -> Cell {
    (p.x.floor() as i32, p.y.floor() as i32)
}
pub fn center(c: Cell) -> V {
    xy(c) + V::splat(0.5)
}
pub const AIR: u8 = 0;
pub const ROCK: u8 = 1;
pub const WOOD: u8 = 2;
pub const ORE: u8 = 3;
pub const LAMP: u8 = 4;
pub const WALL: u8 = 5;
pub fn timber(m: u8) -> bool {
    matches!(m, WOOD | LAMP)
}
pub fn point_in(p: V, size: V) -> bool {
    p.x >= 0. && p.y >= 0. && p.x < size.x && p.y < size.y
}
#[derive(Default)]
pub struct Clock {
    pending: f64,
    dropped: f64,
}
impl Clock {
    /// Remaining whole and fractional ticks after the last scheduling decision.
    pub fn pending(&self) -> f64 {
        self.pending.max(0.)
    }
    /// Seconds discarded by the backlog cap on the most recent call.
    pub fn dropped(&self) -> f64 {
        self.dropped
    }
    pub fn due(&mut self, dt: f64, paused: bool, step: bool) -> usize {
        self.dropped = 0.;
        if paused || step {
            self.pending = 0.;
            return step as usize;
        }
        let requested = self.pending + 60. * dt;
        self.dropped = (requested - 12.).max(0.) / 60.;
        self.pending = requested.min(12.);
        let n = ((self.pending + 1e-8) as usize).min(4);
        self.pending -= n as f64;
        n
    }
}
