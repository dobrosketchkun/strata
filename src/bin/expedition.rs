#![cfg_attr(all(windows, feature = "portable"), windows_subsystem = "windows")]
use strata::{app, checks};
fn main() {
    if app::projects::start() {
        return;
    }
    app::init();
    let seed = app::number("--seed", 37) as u32;
    if app::arg("--entity-editor") {
        macroquad::Window::from_config(
            app::config("Strata / Entity editor", 1280, 800),
            app::entity_editor(),
        );
        return;
    }
    if app::arg("--world-editor") {
        macroquad::Window::from_config(
            app::config("Strata / World editor", 1280, 800),
            app::world_editor(seed),
        );
        return;
    }
    app::init_world(seed);
    if app::arg("--ability-editor") {
        macroquad::Window::from_config(
            app::config("Strata / Ability editor", 1280, 800),
            app::ability_editor(),
        );
        return;
    }
    if app::arg("--check-world") {
        if let Err(e) = strata::worldgen::check(seed) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if app::arg("--bench") {
        checks::benchmark(seed);
        return;
    }
    if app::arg("--check") {
        checks::expedition();
        return;
    }
    if app::arg("--test") {
        app::snapshot(true, seed);
        return;
    }
    macroquad::Window::from_config(
        app::config("Strata / The Sump / Rust", 1152, 716),
        app::expedition(seed),
    );
}
