#![cfg_attr(all(windows, feature = "portable"), windows_subsystem = "windows")]
use strata::{app, checks};
fn main() {
    app::init();
    if app::arg("--material-editor") {
        macroquad::Window::from_config(
            app::config("Strata / Material editor", 1280, 800),
            app::material_editor(),
        );
        return;
    }
    let fps = app::number("--stress", 0);
    if fps > 0 {
        app::stress(fps);
        return;
    }
    let seed = app::number("--seed", 37) as u32;
    if app::arg("--check") {
        checks::scenes();
        return;
    }
    if app::arg("--test") {
        app::snapshot(false, seed);
        return;
    }
    macroquad::Window::from_config(
        app::config("Strata / Matter sandbox / Rust", 1264, 774),
        app::sandbox(),
    );
}
