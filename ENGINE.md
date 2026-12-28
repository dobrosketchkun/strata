# Strata engine

Strata is a specialized 2D engine for destructible worlds. Its shared unit is a pixel of terrain. Fluid and grain particles move through that terrain, collisions drive rigid bodies, and damage can turn a timber structure into several moving pieces.

## What runs where

| Owner | Responsibility |
| --- | --- |
| [strata-engine](engine/src/lib.rs) | Coordinates, fixed-step clock, materials, particle solver, terrain colliders, fracture, joints and physical prop behavior |
| [World](engine/src/world.rs) | Combines the solvers and exposes painting, cutting, terrain updates and simulation ticks |
| [Matter Lab](src/scenes.rs) | Experiment layouts, brush choices and hints |
| [Expedition](src/mine.rs) | Player, camera, streaming, chunk storage and coordination with terrain, regions and creatures |
| [Desktop apps](src/app.rs) | Macroquad window, input, [shared controls](src/app/ui.rs), [pixel renderer](src/view.rs) and desktop launchers |

The two applications depend on the engine. The engine has no dependency on the applications, their world dimensions, a window or graphics hardware. It still contains specific materials, reactions and physical prop types. Its public structs expose internals that may change.

## Build a third simulation

The [sluice example](engine/examples/sluice.rs) is a small host. It fills an upper tank, ticks a closed gate for one second, erases the gate and reports how many water particles reach the lower tank.

```powershell
cargo run --release --locked -p strata-engine --example sluice
cargo test --release --locked -p strata-engine
```

To use it from another Cargo package, point a local dependency at the engine directory. For a package in a sibling directory of `engine/`, use the following entry.

```toml
[dependencies]
strata-engine = { path = "../engine" }
```

1. Create a closed tank with `World::new((width, height), seed)`. Coordinates start at the top left. Positive Y points down.
2. Build terrain with `rect` or `set`. Call `release` to detach unsupported timber and `rebuild` to refresh collision geometry after direct edits. Use `fill` for initial particles in clear space.
3. Use `paint` and `cut` for interaction. When a timber stroke ends, release unsupported cells and rebuild.
4. Call `advance(None)` once per 60 Hz tick. For an interactive host, `Clock::due` converts elapsed seconds into a bounded number of ticks. Each tick includes three solver substeps.
5. Read terrain from `world.cells`, particles from `world.p` and moving parts and poses from `world.rigid`. The host chooses how to draw or measure them.

`World::with_options` selects different terrain, smoke, player and blast behavior. Expedition's [configuration](src/mine.rs) enables cached terrain tiles. Tiles must divide the world exactly. After shifting the active window, the host supplies the new terrain and calls `rebuild_shifted` with the displacement of the old cells in local coordinates. The host owns the offscreen world.

## Authoring and reuse

The [blueprint module](engine/src/blueprint.rs) captures a whole lab scene or a rectangular selection. The [Workshop](README.md#workshop) provides mouse editing, file storage, undo and a temporary playtest. Expedition reads the same parts and scenes from its Field kit.

`Blueprint::capture` uses world coordinates for the selection. It stores particle and body positions relative to that rectangle. Each body keeps its own material cells and axle location. `rotate` changes the pose and velocities while keeping the axle attached to the same cell. `place` builds independent bodies and joints. The host must check gameplay constraints such as player clearance before placing.

The JSON format has a version number and named materials. It supports lab terrain, particles and breakable rigid parts with axles. Expedition-specific props, creatures and chain assemblies are outside the format. A scene is an initial design and does not resume an entire simulation.

## Recommended roadmap

The first milestone covers building and sharing machines. Next, connect machines to gameplay through stable IDs and events, and add repeatable performance measurements.

| Priority | Build | Acceptance test |
| --- | --- | --- |
| 1 | **Scene files and an editor.** First version available in the Workshop. | Build the waterwheel with the mouse, save it and place two copies in Expedition. Cutting one axle leaves the other working. |
| 2 | **A gameplay API.** Give objects stable IDs. Collect creation, collision, ignition, fracture and removal events per tick. Move game rules behind commands and events. | Make a gate open on impact using game code. No change to the particle solver or Rapier wrapper is needed. |
| 3 | **Durable saves.** Separate initial scene data from running state. Version the format, validate loads and make writes recoverable. Save changed chunks, actors, timers, moving pieces, joints and player state. | Break a chain, leave a spinning wheel behind, quit and resume. Check the chain, angle, motion and player state after returning. |
| 4 | **Performance tools.** Show time per simulation phase, draw time, active chunks, body counts, particle pressure on capacity and dropped simulation time. Track representative runs throughout development. | Run a dense flood, repeated blasts and flight across chunk boundaries on a named machine. Report the 95th and 99th percentile frame times and simulated seconds per real second. |
| 5 | **Presentation and distribution.** Add an asset registry, animation and sound driven by events, lighting, input preferences and a packaged build. | Launch on a clean computer without Cargo. Swap a creature's art and sounds without editing the physics. |

Start collecting performance measurements alongside the first milestone. The current [benchmark and stress runs](README.md#physics-and-verification) provide a baseline. The Expedition benchmark excludes GPU uploads and presentation.

An entity-component system or a scripting language can wait until there is a concrete need. Stable references to placed objects would let game code connect switches, doors and machines.

## Limits today

- Expedition caches unloaded terrain and particles in temporary files and keeps moving bodies in memory. Leaving the application discards the run. Distant chunks freeze, and local timber heat outside the active area is lost.
- A world has a 60,000-particle budget. Sustained overload can slow simulated time. Seeds control generation but do not guarantee bit-for-bit replay.
- Steam rises, collides and condenses. A closed pressure vessel would require a gas pressure and heat model.
- Built-in experiment layouts are Rust functions. User designs live in JSON files. Edits in Expedition last for the current session.