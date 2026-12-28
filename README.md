# Strata

Strata is a Rust engine for 2D worlds made of particles and destructible solids. The **Matter Lab** lets you experiment with a small world. **Expedition** builds a scrolling game around the same simulation.

## Run the apps

Use a stable Rust toolchain. Cargo downloads locked dependencies on first launch. Use release builds for interactive play.

| Application | Windows | Cargo |
| --- | --- | --- |
| Matter sandbox | Double-click `run.bat` | `cargo run --locked --release --bin main` |
| The Sump | Double-click `expedition.bat` | `cargo run --locked --release --bin expedition` |

## Use the engine

The [strata-engine crate](engine/) runs without a window. It uses Rayon for particle simulation and Rapier for rigid bodies. The desktop package adds Macroquad rendering, tools, world generation, streaming and gameplay. Read the [architecture and roadmap](ENGINE.md) for current boundaries and priorities.

```powershell
cargo run --locked --release -p strata-engine --example sluice
cargo doc --locked -p strata-engine --no-deps --open
```

## Matter Lab

Select one of 18 experiments with the mouse wheel, scroll bar or arrow buttons. Switch between Matter, Alchemy and Wilds and hover over a tool to see its effect. Paint with the left button or chisel with the right. Change brush size with the wheel over the tank or the Brush slider. Drag an inert wall to preview its straight segment and release to build it. Erase removes inert walls. Release a timber brush to let unsupported structures fall. Pause, Step and Reset are clickable.

Try `run.bat --scene 6 --paused` to start at the Gold foundry. Pour elixir on sand and heat the resulting ore. Point at a pixel to inspect its material. **Wilds** includes blood, meat, burning oil and six new materials.

| Experiment | Try this |
| --- | --- |
| 01 · Breakwater | Blast both supports and chisel the falling deck. |
| 02 · Dam release | Cut through the wooden dam to push the raft downstream. |
| 03 · Hourglass | Widen the throat or adjust friction to regulate the sand. |
| 04 · Empty tank | Build timber from a stone support, then cut it loose. |
| 05 · Firebox | Light the gas under the roof. Try lava on water or snow. |
| 06 · Gold foundry | Use elixir and heat to turn sand into gold. |
| 07 · Bloom vats | Seed water with spores. Heat the gel to release fuel gas. |
| 08 · Chain reaction | Light the powder or interrupt the fuse with water. |
| 09 · Inversion | Wet sky dust at the ceiling to make it fall. |
| 10 · Breach | Try etchant on a dry shelf, then neutralize it with water. |
| 11 · Cold front | Try frost salt on water and lava. |
| 12 · Settling tanks | Compare how stone and inert walls respond to blasts. |
| 13 · Deep tanks | Add sand after the water settles. Compare thin and thick stone walls. |
| 14 · Salt works | Salt and water form brine. Brine melts snow. Sustained heat leaves dry salt. |
| 15 · Ash delta | Add ash to water to make mud. Heat dries it into sand. Ignite the slow-flowing resin in the other tank. |
| 16 · Solar flare | Sprinkle luminous sun dust on oil to form sparkpowder, then light the trail. |
| 17 · Waterwheel | Watch the left tank drain onto the paddles. Fill the right tank to brake the wheel and reverse its spin. |
| 18 · Steam balance | Rising steam pushes up the left bell. Watch the pointer move across the 10° marks. Add steam under the right bell as the first charge condenses. |

Try `run.bat --scene 17 --paused` or `run.bat --scene 18 --paused`. Both machines use breakable timber on a free-turning axle. Chisel off a paddle or puncture a bell to change how it runs. Cut through the center of the brass hub to release it. The steam balance starts with a finite charge of vapor and uses the force of rising particles.

## Workshop

Try `run.bat --editor --scene 17` or click **Editor** at the top of the lab. The simulation pauses while you edit.

1. Click the wooden hub with **Select** to fit a rectangle around the wheel. Alternatively drag a rectangle around terrain, loose bodies and particles together. Include each moving part completely.
2. Click **Save part**. Choose **New empty scene**, then **Place**. Click in two separate places to stamp independent copies. Right-click to stop placing. Add water over one wheel.
3. Click **Test** to run a temporary copy of your design. **Stop** or **Back to edit** restores the original. **Step** advances the design itself by one tick.
4. In Expedition open **Field kit → Prefabs** or run `expedition.bat --prefabs`. Use the arrows to find your part. A teal outline means it fits. Click to place copies, then click **Done**. The preview uses Wide zoom. Fly above Pine Ridge for room to place large machines.

**Placement replaces the entire rectangle**, including empty space. Moving bodies block other stamps. Expedition also protects creatures and the miner. There is no undo in Expedition. Large scenes may only fit in open sky. You can try the built-in Mill wheel, Steam beam and Watermill without saving anything.

| Control | Use |
| --- | --- |
| Material palette | Choose a brush and draw while paused. Roll the wheel to change size. Unsupported timber becomes a loose body when you release the mouse. |
| Axle | Click a loose body to pin it to the background. Click a different cell on that body to move the bearing, or the same cell again to remove it. |
| Move / Duplicate | Click the destination to commit. A move keeps the original until the destination is valid. Duplicates can be placed repeatedly. |
| Rotate 90° | Rotate the selection or pending stamp clockwise, then click to place it. |
| Delete / Undo | Delete the selected rectangle. Undo remembers up to 12 lab edits. Switching experiments or resetting clears history. |
| Save part / Place | Save only the selection, then place it from the library. It carries material, velocity, body shape, spin and axles. |
| Spawn | Click clear space to mark where the miner's feet should go when a full scene is placed in Expedition. Click the flag again to remove it. |
| Save scene / Load scene | Save the full tank with its physics settings and optional spawn. Loading replaces the tank. Expedition uses its own physics settings. |

The library reads versioned JSON files from `workshop/` in the launch directory. Each save creates a new numbered file. You can rename it with the app closed, keeping the `.json` extension. Reopening the editor or Prefabs refreshes the list. Save before using **Reset**, switching experiments or quitting. These files describe designs. They omit solver state, heat history and Expedition progress.

## The Sump

Click **Field kit** at the lower left to pause and travel or select any of the lab's 27 particle types and its building and editing tools. Hold left click to use your selection. Click **Blast** to return to combat. Launch with `expedition.bat --kit` to open the menu immediately.

The mine is continuous. Fly up the winding shaft above the landing to reach daylight, or drop through the bridge to find the lower regions. Travel buttons restore health and keep changes to the world. The table gives the first travel destinations relative to the landing.

| Region | Y | What to look for |
| --- | ---: | --- |
| Pine Ridge | −616 | Open sky, rolling hills, timber pines with resin pockets and a mine entrance |
| The Sump | 0 | The original landing with timber structures, oil and powder |
| Rime Caves | 364 | Snow shelves, icicles, salt, brine and frost deposits |
| Bloom Vaults | 744 | Tall mushrooms, gel, elixir and spore beds |
| Caldera | 1124 | Basalt pillars, lava, ash and fuel gas |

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
| Frost wisp | Rime Caves | Fires a fan of three shards that freeze water |
| Puffball | Bloom Vaults | Lunges and bursts on contact, spreading spores that can turn water into gel |
| Cinder drake | Caldera | Jumps back while spitting three arcs of burning oil. Heat cannot hurt it. |

Water stops incoming projectiles. Hot shots turn a little water into steam. Each creature keeps its health and position when its chunk unloads. Kills last for the rest of the expedition.

Wounded creatures bleed. On death they leave clumps of meat and pools of blood that you can inspect, scatter with a blast or wash away. Pit ticks and crag oxen bleed red, razorwings violet, cinder eyes orange and spitcaps green. Blood quenches fire bolts. Sustained heat turns blood to steam and chars meat until it smokes.

The miner has 100 HP and gets a brief reprieve after each hit. Only creature attacks cost HP. Click **Home** to heal or **Return to landing** after defeat. Both preserve the mine and give you two seconds of protection.

### Exploring

Run `expedition.bat --seed 123` to explore a different mine. Try draining the reservoir on the right and cutting the bridge, or shoot down a suspended skip. The miner can stand on fallen pieces. Terrain generates in every direction from warped noise and scattered landmarks. Seeds are repeatable within Rust. The seed controls initial terrain. Motion and fracture can vary across runs.

The simulation follows the camera with a 9 × 9 grid of 80 × 60 chunks. This keeps a border of active terrain around even the widest view, so particles can move between chunks before they come into sight. Zooming leaves the same 720 × 540 area active. Each chunk reuses its collision geometry until its terrain changes.

Chunks leaving this window freeze. Terrain and particles go into compressed temporary files. The game spreads writes over subsequent ticks and finishes any pending writes before the next shift. Detached bodies freeze in memory by their center chunk and retain their shape, motion and orientation. Smoke vents at the far edge. Other matter can accumulate there. Local wood heat outside the window is discarded. The expedition lasts until you quit.

## Physics and verification

The simulation runs at 60 ticks per second with three particle substeps per tick. Each rendered frame can catch up by four ticks. Both modes have a 60,000-particle limit. A shift that would exceed that limit leaves the old window intact. Small splinters and stone chips become particles. Larger pieces transfer forces to and from the particle solver and can fracture on hard impacts. Sandbox stone can detach from boundary-connected terrain. Expedition bedrock stays static outside blast craters.

Run the following in the project root.

```powershell
cargo test --workspace --locked --release -- --test-threads=1
cargo test --locked --release --lib soak -- --ignored --nocapture
.\run.bat --check
.\expedition.bat --check
.\expedition.bat --bench
.\run.bat --stress 20
.\run.bat --stress 60
```

The Expedition benchmark starts at X −344, Y −401 in Wide view. It measures hovering, repeated blasts, then diagonal flight while firing. It reports average simulation and CPU drawing times, frame time percentiles and the number of samples over 16.67 ms. Each sample includes one physics tick and one render into the pixel buffer. Window presentation, GPU uploads and catch-up ticks are excluded. The flight path can vary slightly with impacts.

The optional soak test simulates a delayed sand pour and 30 further minutes of settling. The stress runs trigger five blasts over six seconds and report simulation time, frame rate and frame latency. Use `--test` with either launcher to render headless PNGs into `target/previews/`. Use `--capture` to capture the desktop interface and exit.