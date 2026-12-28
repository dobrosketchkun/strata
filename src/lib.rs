//! Strata's desktop applications, terrain generation and Expedition gameplay.
pub use engine::{
    cell, center, fluid, point_in, solids, timber, v, world, xy, Cell, Clock, AIR, LAMP, ORE, ROCK,
    V, WALL, WOOD,
};
pub use strata_engine as engine;
pub mod app;
pub mod checks;
pub mod mine;
pub mod monsters;
pub mod props;
pub mod regions;
#[cfg(test)]
mod regression;
pub mod scenes;
pub mod terrain;
pub mod view;
