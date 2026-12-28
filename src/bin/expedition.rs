#![cfg_attr(all(windows, feature = "portable"), windows_subsystem = "windows")]
use strata::{app, checks};
fn main() {
    app::init();
    let seed = app::number("--seed", 37) as u32;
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
