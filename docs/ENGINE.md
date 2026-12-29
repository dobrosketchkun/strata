# Strata engine

Strata is a specialized 2D engine for destructible worlds. Its shared unit is a pixel of terrain. Fluid and grain particles move through that terrain, collisions drive rigid bodies, and damage can turn a timber structure into several moving pieces.

## What runs where

| Owner | Responsibility |
| --- | --- |
| [strata-engine](../engine/src/lib.rs) | Coordinates, fixed-step clock, materials, particle solver, terrain colliders, fracture, joints and physical prop behavior |
| [World](../engine/src/world.rs) | Combines the solvers and exposes painting, cutting, terrain updates and simulation ticks |
| [Matter Lab](../src/scenes.rs) | Experiment layouts, brush choices and hints |
| [Expedition](../src/mine.rs) | Player, camera, streaming, chunk storage and coordination with terrain, regions and creatures |
| [Desktop apps](../src/app.rs) | Macroquad window, input, [shared controls](../src/app/ui.rs), [pixel renderer](../src/view.rs) and desktop launchers |

The two applications depend on the engine. The engine has no dependency on the applications, their world dimensions, a window or graphics hardware. It still contains specific materials, reactions and physical prop types. Its public structs expose internals that may change.

## Build a third simulation

The [sluice example](../engine/examples/sluice.rs) is a small host. It fills an upper tank, ticks a closed gate for one second, erases the gate and reports how many water particles reach the lower tank.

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

`World::with_options` selects different terrain, smoke, player and blast behavior. Expedition's [configuration](../src/mine.rs) enables cached terrain tiles. Tiles must divide the world exactly. After shifting the active window, the host supplies the new terrain and calls `rebuild_shifted` with the displacement of the old cells in local coordinates. The host owns the offscreen world.

## Material registry

The [headless registry](../engine/src/materials.rs) parses [materials.json](../engine/materials.json). A host can validate a candidate with `Registry::parse`. Call `materials::install` once at startup before using any materials. Without an explicit installation the first lookup selects the bundled file. Ordinary worlds share that immutable registry.

For an isolated physics preview, pass `Arc::new(Registry::parse(json)?)` as the last argument to `World::with_materials(size, seed, options, pack)`. Resolve IDs and inspect properties with `world.materials()`. Use `world.add` or `world.fill` to initialize particles with that registry. Each world keeps its definitions through spawning, reactions, thermal changes and decay. The [material editor](MATERIALS.md) rebuilds its disposable world after each accepted edit. Standalone `Kind` helpers, scripts and save formats still use the startup registry.

```rust
use strata_engine::{materials, World};

fn make_world(json: &str) -> Result<World, String> {
    materials::install(json)?;
    let ink = materials::registry().get("MoonInk").ok_or("Missing MoonInk")?;
    let mut world = World::new((96, 64), 37);
    world.fill(10, 5, 16, 12, ink);
    Ok(world)
}
```

The solver looks up compact numeric properties by particle kind. Contact rules compile to ordered rows with 64-bit neighbor masks. A presence mask skips the grid search when no pair can react. Contacts read the old state and apply products together every fourth tick. Heat and timed phase changes run at the solver's 180 Hz substep rate. Products keep position and velocity and receive fresh lifetime, exposure and tag values. The [pack guide](GUIDE.md#material-packs) describes fields, limits and the Rust behaviors retained for specific materials.

Use `kind.material()` for live art and names. The original `fluid::KINDS`, `NAMES` and `COLORS` arrays describe the 27 stock entries. Iterate `materials::registry().materials()` for the full active set. Numeric slots are internal. Workshop JSON records a stable key including phase for added particles. Expedition archives keep the original 27 byte values and an optional table for additional keys. On load, the reader translates both active and dormant pages. A missing material in use returns an unsupported-format error, preserving the checkpoint and backup. Unused entries may be removed.

## Authoring and reuse

The [blueprint module](../engine/src/blueprint.rs) captures a whole lab scene or a rectangular selection. The [Workshop](GUIDE.md#workshop) provides mouse editing, file storage, undo and a temporary playtest. Expedition reads the same parts and scenes from its Field kit.

`Blueprint::capture` uses world coordinates for the selection. It stores particle and body positions relative to that rectangle. Each body keeps its own material cells and axle location. `rotate` changes the pose and velocities while keeping the axle attached to the same cell. `place` builds independent bodies and joints. The host must check gameplay constraints such as player clearance before placing.

Workshop JSON stores terrain, particles, axles, links and props. Include both the weight and its anchor when capturing a chain. Rotation moves the anchor with its support. A scene records an initial design. Live creatures and their combat state belong to Expedition checkpoints.

The engine's [prefab compiler](../engine/src/prefab.rs) converts named shapes, materials and local release links into ordinary blueprints. Use `strata_engine::prefab::compile(json)` after installing the material registry. Kicks, chains, impact capsules and fracture run in the engine. The [desktop host](../src/gameplay.rs) interprets release links on collision.

The [entity catalog](../src/entities.rs) resolves creatures, regional spawn lists, prefabs and script bindings at startup. The [pack guide](ENTITIES.md) covers the files, their limits and how saved actors resolve their definitions.

## Gameplay API

[Events and commands](../engine/src/events.rs) connect the simulation to the host. The desktop [gameplay module](../src/gameplay.rs) implements the impact switch for both applications. The engine knows about objects, links and joints. The host decides what a hit should do.

- `Piece::id()` returns a process-local `ObjectId`. Use `world.pose(id)` to query an active object. For streaming, `Rigid::suspend` and `resume` preserve identity without reporting destruction or creation.
- Read `world.events()` after each `advance`, including every catch-up tick. The slice lasts until the next advance. Commands apply immediately. Their events appear in the next completed batch. Positions are local to the active window at event time.
- Events cover creation, new rigid contacts, ignition, blasts, fracture, removal and axle release. A fracture retires the original ID and reports IDs for the new rigid fragments. Individual particles and static terrain have no object IDs.
- `world.apply(Command::ReleaseAxle(id))`, `Command::Impulse` and `Command::Remove` return false if the object is unavailable. The switch rule requires a surviving switch and an active, pinned target. Hits on an unloaded connection are not replayed later.
- `Piece::target` holds one optional reference. Version 1 JSON stores it as a zero-based index in the local body list, only when both ends were captured. Existing files with no links remain valid. Moves keep identity. Copies, scene loads, undo and test runs instantiate fresh IDs. Stopping a playtest restores the original world.

## Scripted parts

The headless [script module](../engine/src/script.rs) compiles a Rhai function library. Attach a `script::Instance` to a `Piece`, call `World::advance` and then call `Program::step(&mut world, player_center)` once per tick. The desktop host already performs both calls. It handles ordinary impact switches first, leaving scripted links to their functions.

Each function receives a snapshot of one body and its surroundings. The engine collects actions from successful calls, then delivers them in object ID order. The instance keeps its own age, state, countdown and kick flag. Suspending the piece freezes these fields. Fracture retires the script with its owner. Workshop copies receive independent state. A checkpoint stores function names and state, never executable code.

The Lab compiles and checks a replacement library before swapping it in. Reload checks names required by prefabs, the active design and undo history. See the [scripting guide](SCRIPTING.md) for examples, runtime limits and error handling.

For gameplay scripts, compile a [`script::Director`](../engine/src/script/actors.rs), check each entry against its `Role` and keep one `Instance` per actor. Supply `Signals` to `run` and apply the returned `Effect` values in order. A failed call returns no effects and records the error on that instance. The host controls scheduling and collision checks.

[Expedition](../src/powers.rs) casts abilities before physics, runs [creature decisions](../src/monsters.rs) during wildlife updates and samples world events after combat. All enabled events receive the same observations before any of their effects run. Checkpoints store script names and state alongside the actors. The pack supplies the code on restart.

## Expedition saves

[Checkpoint storage](../src/mine/save.rs) belongs to the Expedition host. Format 1 begins with `STRATA` and a little-endian version. Each subsequent block has a byte count and CRC32. A compressed JSON manifest lists dormant chunk coordinates, the active window origin, the miner, wildlife, rigid geometry, poses, attachments, timers, heat and random generator state. The active terrain and particles follow in solver order, then one compressed page per dormant chunk.

The [dormant chunk index](../src/mine/cache.rs) records whether a chunk lives in memory or on disk. Streaming and checkpoint writes consult this index so an older temporary file cannot replace a newer edit. A shift removes incoming entries only after decoding succeeds and all their particles fit. The cache targets 8 MiB of compressed data or 1,024 chunks, whichever fills first. A shift can temporarily add one window beyond that budget. Each subsequent stationary tick writes at most one excess page to disk. A new shift drains any remaining excess first. Failed writes retain the in-memory copy.

On load the host validates the manifest and pages, creates a private streaming cache and rebuilds the collision geometry and joints. A shared index across active and frozen pieces lets it reconnect links using fresh object IDs. Rapier contact history and solver caches are rebuilt, so future motion can diverge slightly. A checkpoint is independent of the Workshop files used to build the scene.

Writes use a per-seed lock and a temporary file in the save directory. The host flushes, syncs and reloads the candidate before replacing the primary. A separate atomic replacement keeps the previous valid checkpoint as a backup. Recovery leaves that backup intact. Unknown versions disable writing for the session.

The [save controller](../src/app/progress.rs) schedules a checkpoint after 7,200 simulation ticks by default. Manual saves restart the timer. One writer handles a snapshot at a time. The game thread copies the active cells and particles, captures the manifest fields and clones the dormant page index. Compressed pages are shared by reference. Each spill uses a unique temporary file so revisiting, modifying and evicting a page cannot overwrite a writer's copy. The worker sorts the page keys, compresses the active data, writes, verifies and rotates files. Exit waits for a pending worker before saving the final state. A failed background write offers a retry and resets the timer to avoid repeated prompts every frame.

Heat samples use a 4 × 4 pixel grid. Leaving the active window freezes each sample in its chunk's local coordinates. Samples return only after the incoming pages have passed validation and fit the particle budget. The optional `frozen_heat` field in the format 1 manifest groups samples by dormant chunk and defaults to empty for existing saves.

## Lighting and effects

The [lighting pass](../src/view/lighting.rs) runs after particles, terrain and moving bodies have filled the canvas. It reads the material IDs used by the inspector and writes only to the color buffer. Sprites and the interface are drawn afterwards. The two apps share the same pass. Its animations use the simulation tick and consume no simulation randomness.

Diffuse light uses a world-aligned grid of 4 × 4 pixels. Each cell keeps the strongest source per color channel. Two sweeps propagate light through air and attenuate it in smoke, steam and water. Opaque cells receive light but pass on only their own emission. Bilinear sampling softens the result. This bounds the cost of a full lava lake but can soften thin shadows or leak light when an emitter and a wall share a cell. Sources outside the canvas are omitted.

The miner's headlamp traces a separate fan of rays up to 96 pixels against the full-resolution material IDs. A one-pixel shutter can block the beam. The light map and beam buffers are reused between frames. Saves contain no lighting cache. A short-lived shot tracer is cosmetic and clears on reload.

## Presentation and app boundaries

The [visual registry](../src/assets.rs) validates sprite rows, palettes, offsets, frame durations and layer references. Each [monster](../src/monsters.rs) holds a motion state and an age in simulation ticks. The timer restarts on transitions. Damage takes priority over windup, attack, movement and idle. A dash or the first nine ticks of attack recovery select the attack pose. Checkpoints preserve the animation clock. Older checkpoints default to idle. Rendering uses no simulation randomness. See the [pack guide](GUIDE.md#make-an-asset-pack).

[Preferences](../src/app/settings.rs) use separate JSON files and a temporary file for replacement. The modal panel suspends simulation while the draft is open. The packaged executables use the directory containing the executable for all relative paths. [Packaging](../tools/package.ps1) creates a portable Windows x64 ZIP with a static C runtime and no audio backend.

The [mixer](../src/audio.rs) and [sound registry](../src/audio/assets.rs) are available to desktop hosts through the optional `audio` feature. The previews never instantiate the mixer. Engine events and Expedition encounters remain available to host code. Audio hosts can process one batch per completed tick, including catch-up ticks. A bounded channel feeds a CPAL output callback with up to twenty voices. The default sound set uses eleven original recordings trimmed, filtered, faded and converted to mono PCM for eighteen cues. The material sounds setting belongs to the optional audio host.

## Performance measurements

Set `world.timings = Some(Default::default())` before a batch of ticks. Read and clear it with `world.timings.take()` afterwards. [Phase timings](../engine/src/profile.rs) accumulate elapsed milliseconds across all three particle substeps and any catch-up ticks. Measuring around whole passes includes time waiting for parallel workers. The default is off.

The [desktop measurements](../src/perf.rs) use the same frame samples and nearest-rank percentiles for the [live monitor](../src/app/performance.rs) and [headless benchmark](../src/checks/bench.rs). The live frame ends when the next frame starts. The host measures chunk streaming separately from solver work. Clock diagnostics expose the backlog and time dropped by the latest scheduling decision. See the [monitor guide](GUIDE.md#performance-monitor).

### Initial paced measurements

Three runs of `expedition.bat --bench --paced` used seed 37, a Windows x86-64 release build and eight Rayon workers on an AMD Ryzen 7 5800H. Each column reports the median of the three run results. Frames include pacing sleep and exclude the desktop interface and GPU presentation.

| Scenario | Simulated ticks | p95 frame | p99 frame | Simulated seconds per wall second |
| --- | ---: | ---: | ---: | ---: |
| Hover | 120 | 17.31 ms | 24.90 ms | 0.996 |
| Repeated blasts | 240 | 17.29 ms | 19.16 ms | 0.998 |
| Flight and blasts | 360 | 17.24 ms | 20.35 ms | 0.999 |
| Dam break | 180 | 24.38 ms | 33.23 ms | 0.995 |

The first run had a severe stall during hover, with a 608 ms maximum frame and 2.88 seconds dropped. The two repeats dropped no time. The cause of the stall is unresolved. Across runs, the flood spent 9.63–12.45 ms per frame on density and force calculations combined. Flight crossed six window boundaries each time and peak streaming time ranged from 5.99 to 8.66 ms. These are useful targets for optimization. A separate paired 16-particle test measured a median 1.19 microseconds per tick for timing and sample collection, excluding the overlay.

### Particle neighbor reuse

The [particle solver](../engine/src/fluid.rs) visits the grid during the density pass and keeps nearby particle indices in traversal order. Positions remain fixed until integration, so the force pass can reuse that list within the same substep. A water particle surrounded exclusively by water uses the same pressure and viscosity calculation without the material checks. The solver rebuilds the grid after each integration and skips the density pass when neither liquid nor wind is present.

Each record holds density and up to 29 contacts in 64 bytes. The extra scratch space at 60,000 particles is about 3.4 MiB relative to storing density alone. Air, dry grains without a density calculation, crowded particles and input slices beyond the 16-bit index range use a full grid search. A separate dam test sampled 390,600 particle neighborhoods over 18 frames. Only 38.7% fit in the initial 13-contact record, while 97.6% fit in the 29-contact record. The original and revised dam simulations matched through 210 ticks.

The following comparison alternated the previous and revised release builds on the same Ryzen 7 5800H with eight workers and seed 37. Each entry is the median of three runs of `expedition.bat --bench`. These uncapped CPU frame times include one tick and one pixel render. They exclude the pacing sleep used in the earlier table.

| Scenario | Previous p50 | Revised p50 | Previous p95 | Revised p95 |
| --- | ---: | ---: | ---: | ---: |
| Hover | 7.18 ms | 7.27 ms | 8.71 ms | 9.93 ms |
| Repeated blasts | 7.91 ms | 7.00 ms | 10.95 ms | 10.45 ms |
| Flight and blasts | 7.62 ms | 7.31 ms | 10.94 ms | 11.10 ms |
| Dam break | 10.38 ms | 7.22 ms | 13.48 ms | 10.53 ms |

The clearest gain was the dam break. The median combined density and force cost fell from 7.98 to 5.05 ms per frame. Hover and flight still had slower frames at the 95th percentile. Separate paired solver tests showed little change for dry sand and smoke.

### Chunk streaming measurements

The streaming benchmark drives the camera one pixel per tick with physics and rendering idle. It covers 48 crossings per scenario. The table shows the median of three runs per build on the same Ryzen 7 5800H, with eight workers, seed 37 and release builds. These times measure a single window shift. The test route fits in the memory cache.

| Scenario | Previous p50 | Revised p50 | Previous p95 | Revised p95 |
| --- | ---: | ---: | ---: | ---: |
| Explore new terrain | 3.24 ms | 2.24 ms | 3.93 ms | 2.82 ms |
| Return along the route | 2.25 ms | 1.13 ms | 3.14 ms | 1.60 ms |
| Repeated boundary crossing | 5.82 ms | 1.24 ms | 8.59 ms | 1.70 ms |

### Lighting measurements

Three alternating pairs of uncapped Expedition runs compared `17ceb1c` with dynamic lighting enabled in the revised build. Both ran on Windows x86-64 in release mode with seed 37, Wide zoom and eight workers. Draw columns give the median of each build's three mean CPU rendering times. The frame percentiles include simulation and drawing. The benchmark excludes GPU submission and presentation.

| Scenario | Previous draw | Lit draw | Lit frame p95 | Lit frame p99 |
| --- | ---: | ---: | ---: | ---: |
| Hover | 1.42 ms | 1.97 ms | 8.35 ms | 10.31 ms |
| Repeated blasts | 1.42 ms | 1.96 ms | 10.15 ms | 13.87 ms |
| Flight and blasts | 1.70 ms | 2.27 ms | 11.01 ms | 13.21 ms |
| Dam break | 1.06 ms | 1.65 ms | 11.00 ms | 12.85 ms |

One additional lit run with `--bench --paced` sustained 0.998–1.000 simulated seconds per wall second and dropped no simulation time. Eight of 883 frames exceeded the 16.67 ms CPU budget. The longest frame took 30.66 ms during flight.

### Checkpoint measurements

One Windows x64 release run of `expedition.bat --bench --save` with seed 37 measured 100 snapshots of each stationary world. The verified write column is the median of three separate commits to a temporary slot after an initial warm-up save. The benchmark times the two stages in isolation. It excludes thread startup, simultaneous gameplay and display work.

| World | Active particles | Capture p50 | Capture p95 | Capture p99 | Verified write |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dam break | 21,700 | 0.197 ms | 0.253 ms | 0.270 ms | 21.3 ms |
| 120 chunk crossings | 17,805 | 0.361 ms | 0.416 ms | 0.614 ms | 109.4 ms |

## Recommended roadmap

The Workshop, gameplay API, Expedition checkpoints, performance monitor and dynamic lighting are available. Use measurements to prioritize simulation improvements before adding more rendering work.

| Priority | Build | Acceptance test |
| --- | --- | --- |
| 1 | **Scene files and an editor.** First version available in the Workshop. | Build the waterwheel with the mouse, save it and place two copies in Expedition. Cutting one axle leaves the other working. |
| 2 | **A gameplay API.** First version available for rigid objects and material ignition. | Make a gate open on impact using game code. No change to the particle solver or Rapier wrapper is needed. |
| 3 | **Durable saves.** Expedition saves per seed, verifies each checkpoint and keeps a backup. | Break a chain, leave a spinning wheel behind, quit and resume. Check the chain, angle, motion and player state after returning. |
| 4 | **Performance tools.** Both applications have a live monitor. Expedition has uncapped and paced CPU benchmarks. | Run a dense flood, repeated blasts and flight across chunk boundaries on a named machine. Report the 95th and 99th percentile frame times and simulated seconds per real second. |
| 5 | **Presentation and distribution.** Animated asset packs, persistent preferences and portable Windows builds are available. Sound is opt-in for developers. | Extract the ZIP on a clean computer, launch both apps and edit a creature's poses without rebuilding. |
| 6 | **Background checkpoints.** Expedition supports timed saves and preserves heat in dormant chunks. | Revisit and edit a chunk while saving. Confirm that the earlier checkpoint still has the original material and heat. Close during another save and restore the latest state. |
| 7 | **Material packs.** Physics, contact reactions and thermal transitions can be edited in JSON. | Add a grain and a reaction, try them in both previews, then reorder the pack and recover the material in a saved dormant chunk. |
| 8 | **Creatures and prefabs.** Edit attacks, regional populations, destructible parts, switches and prop payloads in JSON. | Place two copies of a machine, release one and check that the other stays pinned. Reload an expedition containing a custom creature and an armed charge. |
| 9 | **Scripted machines.** Attach Rhai functions to rigid bodies in the Workshop or a prefab. | Edit a fountain without restarting, reject a bad reload, then save and resume a kicked fuse in an unloaded chunk. |
| 10 | **Gameplay scripts.** Control creature tactics, player abilities and world events in Expedition. | Check that cover blocks attacks, switching tools preserves cooldowns and a dormant creature resumes its script after loading. |
| 11 | **World generation.** [Define layouts, biomes, structures and populations](WORLDGEN.md) in an asset pack. | Place a tank across four chunks, alter it and return after unloading. Switch layouts without touching the classic seed. |
| 12 | **Visual world editor.** [Preview and edit world packs](WORLDGEN.md#visual-editor) in a separate window. | Duplicate a biome, paint a tank, place an encounter and reopen the pack. Verify that an obstructed landing or external file edit prevents replacement. |
| 13 | **World playtesting.** [Run a draft](WORLDGEN.md#playtest-a-draft) through Expedition in the editor. Each mine shares an immutable map with its generator, renderer and script bindings. | Blast a tank, step the simulation, travel and reset. Return to the same draft and undo the last edit. Check that saves and preferences are unchanged. |
| 14 | **Entity editor.** [Author creatures, animations and props](ENTITIES.md#visual-editor) against a draft catalog. | Test an unsaved volley, change a frame, kick a custom capsule and reload the saved pack. |
| 15 | **Material editor.** [Create substances and contact rules](MATERIALS.md) using the live mixing chamber. | Change a product, mix an unsaved material, verify decay, then save and reopen the pack. |
| 16 | **Ability editor.** [Build player abilities and world events](ABILITIES.md) and try them in a disposable Expedition range. | Fire a draft projectile through a test room, change its payload, trigger a guard on damage and resume a checkpoint with a shot in flight. |
| 17 | **[Strata Studio](STUDIO.md)** manages projects, shares an asset browser across four editors and runs disposable previews. | Create a project, try a draft in Expedition, save, switch tools and export the eight definitions without changing the original pack or campaign. |

Compare [benchmark and stress runs](GUIDE.md#physics-and-verification) with the same seed, worker count, build profile and pacing mode. The Expedition benchmark excludes GPU uploads and presentation.

## Limits today

- Distant chunks freeze. Snapshot cost grows with the number of explored chunks and frozen objects. Saving and verifying still processes the entire archive. A large run can take longer to close.
- A world has a 60,000-particle budget. Sustained overload can slow simulated time. Seeds control generation but do not guarantee bit-for-bit replay.
- Steam rises, collides and condenses. A closed pressure vessel would require a gas pressure and heat model.
- Most experiment layouts are Rust functions. Payload range and Signal works assemble ordinary and scripted prefabs respectively in file order. New attack types, collision rules and script actions require Rust.
