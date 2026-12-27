# Strata

The Rust project has two native applications. Run them from this directory with a stable Rust toolchain. Cargo downloads the locked dependencies and compiles them on the first run. Both applications simulate particles on the CPU with Rayon, use Rapier for rigid bodies and display the resulting pixel buffer with Macroquad.

| Application | Windows | Cargo |
| --- | --- | --- |
| Matter sandbox | Double-click `run.bat` | `cargo run --locked --release --bin main` |
| The Sump | Double-click `expedition.bat` | `cargo run --locked --release --bin expedition` |

The [Python reference](python/README.md) and standalone Level Lab live under `python/`. The Rust applications do not load Python or Taichi. Use release builds for interactive play.

## Matter sandbox

Select one of 13 experiments with the mouse wheel, scroll bar or Up and Dn buttons. Each scene suggests a brush and an experiment. Switch between Matter and Alchemy and hover over a tool to see its effect. Paint with the left button or chisel with the right. Change brush size with the wheel over the tank or the Brush slider. Drag an inert wall to preview its straight segment and release to build it. Erase removes inert walls. Release a timber brush to let unsupported structures fall. Pause, Step and Reset are clickable.

Try `run.bat --scene 6 --paused` to start at the Gold foundry. Pour elixir on sand and heat the resulting ore. [The experiment guide](python/README.md#experiments) describes all 13 setups.

## The Sump

The camera starts on **Wide**. Use the mouse wheel over the mine or click **−** and **+** below the view to switch between Wide (384 × 216), Mid (288 × 162) and Close (192 × 108). Close is the original view. You can change zoom while paused.

Walk with A/D or the arrow keys. Use W or Space to rise and S to descend. Hold the right button to fly toward the pointer. Click Hover for unlimited flight without gravity. Hold the left button to blast. The first solid along the shot takes the hit. Point at a pixel to inspect it below the view. Home returns to the landing without resetting the mine. Pause stops the simulation.

Click **Kick** to switch the left button between kicking and blasting. Aim at a nearby object and hold to repeat. Middle-click or hold E for a kick without changing modes. You can kick loose pieces of broken structures too.

| Starting dock | What to try |
| --- | --- |
| Braced crate on the left | Kick it under the hopper. Blast it to split the wood. |
| Hanging counterweight | Fly up beside the weight and kick it as it swings back. Three landed kicks snap the chain. Point at the links to see how many hits remain, or blast the chain directly. |
| Red impact keg on the right | Stand beside the keg on the bridge and kick it toward the tank. It flashes when armed and explodes on a hard landing or collision. |

More props appear in open spaces throughout the mine. Moving props, damaged chains and armed kegs retain their state when you leave and return.

### Creatures

Move away from the landing to draw their attention. Watch for the attack cue, then dodge, take cover or kick to interrupt the attack. A blast hits the first creature or solid in its path. Fire, explosions and fast-moving debris can hurt creatures too.

| Creature | First encounter | Attack |
| --- | --- | --- |
| Pit tick | Near the left hopper | A small ground hunter that leaps at you |
| Razorwing | Above the hopper | Circles near you and dives at the spot where it saw you |
| Cinder eye | Above the right reservoir | Hovers at a distance and shoots fire bolts |
| Crag ox | Beyond the reservoir | A heavy ground charger that can smash timber |
| Spitcap | Farther along the right passage | Backs away and lobs etchant over low obstacles |

Water stops both kinds of projectile. Fire bolts turn a little water into steam. Each creature keeps its health and position when its chunk unloads. Kills last for the rest of the expedition.

Wounded creatures bleed. On death they leave clumps of meat and pools of blood that you can inspect, scatter with a blast or wash away. Pit ticks and crag oxen bleed red, razorwings violet, cinder eyes orange and spitcaps green. Blood quenches fire bolts. Sustained heat turns blood to steam and chars meat until it smokes.

The miner has 100 HP and gets a brief reprieve after each hit. Only creature attacks cost HP. Click **Home** to heal or **Return to landing** after defeat. Both preserve the mine and give you two seconds of protection.

### Exploring

Run `expedition.bat --seed 123` to explore a different mine. Try draining the reservoir on the right and cutting the bridge, or shoot down a suspended skip. The miner can stand on fallen pieces. Terrain generates in every direction from warped noise and scattered landmarks. Seeds are repeatable within Rust. The Rust random generator and rigid-body solver differ from Python, so placement and trajectories can vary between implementations.

The simulation follows the camera with a 9 × 9 grid of 80 × 60 chunks. This keeps a border of active terrain around even the widest view, so particles can move between chunks before they come into sight. Zooming leaves the same 720 × 540 area active. Each chunk reuses its collision geometry until its terrain changes.

Chunks leaving this window freeze. Terrain and particles go into compressed temporary files. The game spreads writes over subsequent ticks and finishes any pending writes before the next shift. Detached bodies freeze in memory by their center chunk and retain their shape, motion and orientation. Smoke vents at the far edge. Other matter can accumulate there. Local wood heat outside the window is discarded. The expedition lasts until you quit.

## Physics and verification

The simulation runs at 60 ticks per second with three particle substeps per tick. Each rendered frame can catch up by four ticks. Both modes have a 60,000-particle limit. A shift that would exceed that limit leaves the old window intact. Small splinters and stone chips become particles. Larger pieces transfer forces to and from the particle solver and can fracture on hard impacts. Sandbox stone can detach from boundary-connected terrain. Expedition bedrock stays static outside blast craters.

Run the following in the project root.

```powershell
cargo test --locked --release -- --test-threads=1
cargo test --locked --release --lib soak -- --ignored --nocapture
.\run.bat --check
.\expedition.bat --check
.\expedition.bat --bench
.\run.bat --stress 20
.\run.bat --stress 60
```

The Expedition benchmark starts at X −344, Y −401 in Wide view. It measures hovering, repeated blasts, then diagonal flight while firing. It reports average simulation and CPU drawing times, frame time percentiles and the number of samples over 16.67 ms. Each sample includes one physics tick and one render into the pixel buffer. Window presentation, GPU uploads and catch-up ticks are excluded. The flight path can vary slightly with impacts.

The optional soak test simulates a delayed sand pour and 30 further minutes of settling. The stress runs trigger five blasts over six seconds and report simulation time, frame rate and frame latency. Use `--test` with either launcher to render headless PNGs into `target/previews/`. Use `--capture` to capture the desktop interface and exit.
