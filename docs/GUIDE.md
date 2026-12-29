# Strata user guide

[Start here](../README.md) · [Matter Lab](#matter-lab) · [Workshop](#workshop) · [Expedition](#the-sump) · [Settings](#settings) · [Verification](#physics-and-verification)

## Run the apps

**Windows** is the only platform tested so far. You can use the launchers in a source checkout or extract the [portable Windows build](PORTABLE.txt) into a writable folder.

**Linux and macOS** builds are untested. To try either platform, use the Cargo commands below. On Linux, the current windowing backend requires X11 or XWayland.

For all source builds, install stable Rust and run commands from the repository root. Cargo downloads locked dependencies on the first launch. Use release builds for interactive play.

| App | Windows launcher | Cargo command |
| --- | --- | --- |
| Studio | `studio.bat` | `cargo run --locked --release --bin expedition -- --studio` |
| Matter Lab | `lab.bat` | `cargo run --locked --release --bin main` |
| Expedition | `expedition.bat` | `cargo run --locked --release --bin expedition` |

To follow a `.bat` example on Linux or macOS, use the matching Cargo command and put the app's flags after `--`. These examples start the waterwheel in Matter Lab and open the Amber campaign with the Field kit in Expedition.

```sh
cargo run --locked --release --bin main -- --scene 17
cargo run --locked --release --bin expedition -- --world amber --kit
```

Open an editor from Studio. On Windows, you can also run these commands directly on the current pack.

| Tool | PowerShell in a source checkout | PowerShell in the portable folder |
| --- | --- | --- |
| World | `.\expedition.bat --world-editor` | `.\Expedition.exe --world-editor` |
| Materials | `.\lab.bat --material-editor` | `& '.\Matter Lab.exe' --material-editor` |
| Entities | `.\expedition.bat --entity-editor` | `.\Expedition.exe --entity-editor` |
| Abilities | `.\expedition.bat --ability-editor` | `.\Expedition.exe --ability-editor` |
| Amber campaign | `.\expedition.bat --world amber --kit` | `.\Expedition.exe --world amber --kit` |

## Strata Studio

Launch [Studio](#run-the-apps), choose **New project** or **Duplicate pack**, then browse the generated terrain and click an asset to edit it. Switch between World, Materials, Entities and Abilities in one workspace. **Play draft** runs Expedition with your unsaved edits. **Test in Lab** opens Matter Lab with the same pack. Tests leave campaign saves alone. [Manage projects and export a pack](STUDIO.md).

## Ability editor

In Studio, click **Abilities** and aim **Glacier bolt** at the pool. Change the payload, gravity or blast size and test again. In **World events**, select **Second wind** and click **Hit player** to trigger a shield. **Save pack** writes `expedition.json`. Restart Expedition to see the results in **Field kit → Powers**. Read the [ability editor guide](ABILITIES.md).

## Material editor

In Studio, click **Materials** and watch Moon dust mix with Water. Click **Turns into**, choose Gold and watch the product counts change. Create a liquid, grain or gas, adjust its physics and color, and try your own contact rules in the live chamber. **Save pack** writes `materials.json`. Restart the previews to load it. See the [material editor guide](MATERIALS.md).

## Entity editor

In Studio, click **Entities** to design creature variants, paint animation frames and build props. Try a volley against the movable target or kick a capsule in the physics test. **Save pack** writes the edited files under `asset-pack`. Restart Expedition or the Lab to use them. See the [visual editor guide](ENTITIES.md#visual-editor).

## Settings

Click the sliders icon beside the frame rate or launch with `--settings`. The world pauses while you edit. **Apply** saves, **Cancel** discards the draft and **Defaults** resets the draft. Lighting, wheel direction and startup pause are independent in each app. Reversing the wheel leaves list scrolling and the zoom buttons unchanged.

The Lab remembers the last experiment you clicked and the brush size. A command-line `--scene` selection is temporary. Expedition remembers camera zoom for new runs. Resuming restores the checkpoint camera. Settings live in `settings/lab.json` and `settings/expedition.json`. These files are independent of your worlds. An amber sliders icon indicates a write failure.

## World generation

In Studio, click **World** for the [visual editor](WORLDGEN.md#visual-editor). Choose a biome, adjust the cave sliders, and drag the preview to explore. **Paint templates** opens a grid for building your own structures. Click **Playtest** to run the unsaved draft at the flag or **Pick start** to choose a spot. **Back to editor** discards the run and keeps your edits. See [playtesting a draft](WORLDGEN.md#playtest-a-draft). **Save world** writes `asset-pack/world.json`. Restart Expedition to play a saved layout.

In Studio, choose the **amber** layout, set the start biome to **Amber Refinery** and click **Playtest**. For a persistent campaign, use the Amber command above and choose **Amber Refinery** in the Field kit. Break the resin still on the left or blast open the gold separator on the right. This layout inserts a new layer below the Sump. Use the arrows below the destinations for the next page. Expedition uses the default layout unless you specify another.

Edit [world.json](../assets/world.json) through an asset pack to change the layers, cave shapes, mineral deposits, buildings, creatures and props. See [Authoring worlds](WORLDGEN.md) for a complete biome example and save compatibility. Check a layout with `expedition.bat --check-world --world amber`.

## Creatures and prefabs

In Expedition, open **Field kit → Place creatures**. Choose a creature with the arrows, click open space for each copy and click **Done** to resume. Try a Bloom seeder above water or a Rime ram facing a timber wall. Use **Field kit → Prefabs** to place the Frost capsule, then kick it into a wall. For a temporary world run `expedition.bat --creatures --no-save`.

In Matter Lab, pick **22 · Payload range** to run three machines together. The Editor library also offers each design separately. Edit [creatures.json](../assets/creatures.json) and [prefabs.json](../assets/prefabs.json) through an asset pack to define new variants, attacks, props and structures. See the [authoring guide](ENTITIES.md) for examples and save compatibility. Validate with `lab.bat --check-entities`.

## Scripting

### Script a machine

Open **Matter Lab → 23 · Signal works**, then **Editor → Script**. Choose a function and click a rigid body. Use **Test** to see how it responds to nearby water, collisions, timers and links. In Expedition, open **Field kit → Prefabs**, place a **Fuse crate**, then kick it and move away.

The portable ZIP includes `asset-pack/behaviors.rhai`. From source, copy [the bundled functions](../assets/behaviors.rhai) there. Edit the file, click **Reload** in the Script panel and try the change. Existing timers and state survive reload. See the [scripting guide](SCRIPTING.md) for the API, limits and a snow cannon example.

### Expedition powers

In Expedition, open **Field kit → Powers**. Turn on **Cave dust**, equip **Ember drill** and fire into a wall underground. Try **Frost jet** on a pool or **Vault** to leap over an enemy. Hold left click to repeat when ready. Click **Blast** to switch back. **Snowfall**, **Cave dust**, **Harvest** and **Second wind** can run together. All events start off.

Edit [expedition.rhai](../assets/expedition.rhai) for the actions and [expedition.json](../assets/expedition.json) for the menu. The Bloom seeder and Rime ram use functions from the same file. See [Expedition scripts](SCRIPTING.md#expedition-scripts) to add an ability without rebuilding.

| Try from source | Command |
| --- | --- |
| Open the editor with scripted parts labeled | `lab.bat --scene 23 --scripts` |
| Place scripted machines in a temporary expedition | `expedition.bat --scripts --no-save` |
| Try abilities and world events in a temporary expedition | `expedition.bat --powers --no-save` |
| Check script syntax, bindings and sample inputs | `lab.bat --check-scripts` |

## Creature art and animation

### Make an asset pack

In the portable folder, edit `asset-pack/registry.json`. For the source version, copy [assets/registry.json](../assets/registry.json) to that location beside the launchers. Alternatively set `STRATA_ASSETS` to a pack directory. Restart Expedition to reload. Removing the override or loading an invalid pack restores the embedded visuals.

1. Change the first entry in `creatures.Ox.colors` to `30fe99`. Look for the green ox to the right of the landing.
2. The four colors represent base, highlight, shadow and eye. Draw with `b`, `h`, `s`, `E` or `e`. Use `.` for empty pixels and `#` for outline. Rows must have equal width within 32 × 32 pixels.
3. Each creature has `idle`, `moving`, `windup`, `attack` and `hurt` clips. Each clip loops over 1–64 frames. A missing state uses idle, or the base sprite if idle is absent. Earlier sprite-only packs inherit the stock animated limbs.
4. Edit `ticks` to hold a frame longer. At 60 Hz, 6 ticks last 100 ms. A frame may name a `layer` drawn behind the body, replace the body with `sprite`, or shift both with `offset`. A layer's `at` is its top left relative to the creature center. Positive X points forward and positive Y down. Keep offsets between −32 and 32. Editing poses leaves collision and attack timing intact.

For example, try this two-frame idle clip for the Razorwing. Use layer names from its own `layers` table.

```json
[{"ticks": 8, "layer": "rest1"}, {"ticks": 8, "layer": "rest3", "offset": [0, -1]}]
```

Run `expedition.bat --test` to export `target/previews/creatures.png`. Each row shows one species in idle, two moving poses, windup, attack and recoil.

## Material packs

Try `lab.bat --scene 21` for the Moon still or `expedition.bat --kit --pack` for the test tank. The shipped pack adds moon dust, moon ink, dream mist, star salt, wax beads and molten wax. Heat the beads, then cool the melt with water.

Edit `asset-pack/materials.json` beside the portable executables. In a source checkout, copy [the bundled file](../engine/materials.json) to `asset-pack/materials.json` beside the launchers. Both apps also accept a directory via `STRATA_ASSETS`. Restart after editing. Run `lab.bat --check-materials` from a source checkout to validate the file and list the extra materials. An invalid file shows a warning in the previews and falls back to bundled definitions.

### Add a particle

Append this object to the `materials` array, separating entries with commas.

```json
{"id":"Coral","name":"Coral sand","color":"ff706b","phase":"grain","mass":2.7,"drag":1.4,"cohesion":12,"hint":"Try water to turn this sand to gold."}
```

Append this rule to `reactions` and restart. In Expedition, hover over **Coral sand** in **Field kit → Pack**, then click **Water**. The sand turns to gold and the water remains.

```json
{"from":"Coral","near":"Water","into":"Gold"}
```

Keep all 27 built-in IDs and their phases. Version 1 allows up to 36 additional materials total, including the six examples, and 512 contact rules. Each ID must be unique, with 1–40 ASCII letters, digits or underscores. Keep display names within 14 characters and optional hints within 96. Colors use six hexadecimal digits. An optional `glow` uses the same format for emitted light.

| Property | Meaning |
| --- | --- |
| `phase` | `grain` uses granular friction, `liquid` uses fluid pressure and `gas` drifts through the air. |
| `mass`, `drag` | Required. Mass 0.1–20 scales fluid acceleration and grain impacts. Gases use a separate force model. Drag 0–40 damps velocity. |
| `gravity`, `rise` | Gravity multiplier −3 to 3 for liquids and grains, default 1. Gases require vertical acceleration `rise` from −160 to 160. Positive rises. |
| `viscosity`, `cohesion` | Additional fluid viscosity 0–80. Like grains attract with cohesion 0–200. Both default to zero. |
| `heat`, `wet`, `fuel` | Heat strength 0–8, default 0. Wet neighbors cool hot particles. Fuel holds flames near the surface. Both flags default to false. |
| `heated`, `quenched` | Use `{"after":0.5,"into":"Steam"}`. A cool material accumulates the strongest adjacent heat per second. A hot one accumulates one unit per second of wet contact. Thresholds range from 0.01 to 600. Exposure falls when contact ends. |
| `lifetime`, `decay` | For liquids and gases, set a range in seconds such as `[3,6]` within 0.05–1000. Set `decay` to a product ID or omit it to let the particle disappear. |

Contact rules inspect neighbors within 1.9 pixels every four simulation ticks. The first matching rule for a particle wins. Both sides see the same original state. Add a reverse rule to change both reactants. Use `"$hot"` for any heating neighbor. Optional `every` (1–10000) staggers conversion across particles and cycles. Optional `tag` (0–7) filters the source, for example `0` excludes splinters and rubble from ordinary sand reactions.

Keep your material file with your saves. Reordering entries is safe. Restore missing IDs with their original phase before opening a world or design that uses them. Changing properties applies the new physics to existing particles. Special behaviors including corrosion, sparkpowder explosions and timber fracture still use Rust code.

## Build a portable ZIP

From a Windows x64 Rust MSVC development environment, run this command at the project root. It sets the execution policy for just this PowerShell process.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\tools\package.ps1
```

Append `-Offline` with cached dependencies. The script links the runtime statically, stages the two GUI executables, the editable asset pack, instructions and third-party notices, then writes `dist/Strata-Windows-x64.zip`. Only the staged files enter the ZIP. See [portable instructions](PORTABLE.txt) for moving existing data.

## Optional developer audio

The two previews never start an audio stream. Developers can enable the `audio` feature in their own host and call `strata::audio::Audio::new(false)` followed by `tick(&world, None)` once per simulation tick. Linux audio builds need the ALSA development headers and pkg-config. Run `cargo run --locked --release --features audio --example sound_check` to export `target/previews/sounds.wav` without opening a device.

Copy the full source `assets` folder for an audio pack. Cues accept 16-bit PCM WAV files, mono or stereo at 8–96 kHz for up to four seconds. Adjust gain (0–2), pitch (0.25–3) and cooldown in ticks. Set `"material_sounds": true` for splashes, ignition and fire in an audio-enabled host.

## Use the engine

The [strata-engine crate](../engine/) runs without a window. It uses Rayon for particle simulation and Rapier for rigid bodies. The desktop package adds Macroquad rendering, tools, world generation, streaming and gameplay. Read the [architecture and roadmap](ENGINE.md) for current boundaries and priorities.

```powershell
cargo run --locked --release -p strata-engine --example sluice
cargo doc --locked -p strata-engine --no-deps --open
```

## Matter Lab

Select one of 23 experiments with the mouse wheel, scroll bar or arrow buttons. Switch between Matter, Alchemy, Wilds and Pack and hover over a tool to see its effect. Paint with the left button or chisel with the right. Change brush size with the wheel over the tank or the Brush slider. Drag an inert wall to preview its straight segment and release to build it. Erase removes inert walls. Release a timber brush to let unsupported structures fall. Pause, Step and Reset are clickable.

Try `lab.bat --scene 6 --paused` to start at the Gold foundry. Pour elixir on sand and heat the resulting ore. Point at a pixel to inspect its material. **Wilds** includes blood, meat, burning oil and six new materials.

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
| 19 · Impact sluice | A falling stone strikes the switch on the right. The hatch under the water tank drops open. Remove the stone before testing to keep the tank full. |
| 20 · Light gates | Click the striped plugs with Erase to pour lava, sun dust and elixir into separate pools. Watch the light move down the chutes. |
| 21 · Moon still | Add moon dust to water. Heat the ink with fire and watch the mist turn into glowing star salt. Try mixing the salt with oil. |
| 22 · Payload range | Watch a falling hammer open the sluice above a spore capsule. Cut the hanging weight loose. The sun charge breaks the bridge on the right. |
| 23 · Signal works | The water sensor starts a delayed release, the fountain changes direction and a falling hammer fires two flares. |

Try `lab.bat --scene 17 --paused` or `lab.bat --scene 18 --paused`. Both machines use breakable timber on a free-turning axle. Chisel off a paddle or puncture a bell to change how it runs. Cut through the center of the brass hub to release it. The steam balance starts with a finite charge of vapor and uses the force of rising particles.

### Inspect a machine

Run `lab.bat --scene 19 --editor`. Click **Event log** above the experiment list, then **Test**. The plate on the right has a striped edge and a wire to the hatch. Watch for the collision and the axle release. Click **Stop** to restore the design.

The log keeps 128 recent rows, newest first. Scroll with the mouse wheel or arrows. The left column gives the simulation tick. Hover over a rigid body with the log open to see its ID. The log groups creation and ignition bursts and hides contacts slower than 4 pixels per second. The engine exposes the full event batch for each tick.

## Workshop

Try `lab.bat --editor --scene 17` or click **Editor** at the top of the lab. The simulation pauses while you edit.

1. Click the wooden hub with **Select** to fit a rectangle around the wheel. Alternatively drag a rectangle around terrain, loose bodies and particles together. Include each moving part completely.
2. Click **Save part**. Choose **New scene**, then **Place**. Click in two separate places to stamp independent copies. Right-click to stop placing. Add water over one wheel.
3. Click **Test** to run a temporary copy of your design. **Stop** or **Back to edit** restores the original. **Step** advances the design itself by one tick.
4. In Expedition open **Field kit → Prefabs** or run `expedition.bat --prefabs`. Use the arrows to find your part. A teal outline means it fits. Click to place copies, then click **Done**. The preview uses Wide zoom. Fly above Pine Ridge for room to place large machines. The built-in Watermill and Impact sluice move the miner to the flag on a dry platform. Use **Spawn** before saving your own full-size scenes so the preview can overlap the miner.

**Placement replaces the entire rectangle**, including empty space. Moving bodies block other stamps. Expedition also protects creatures and the miner. There is no undo in Expedition. Large scenes may only fit in open sky. You can try the built-in Mill wheel, Steam beam, Watermill and Impact sluice without saving anything.

| Control | Use |
| --- | --- |
| Material palette | Choose a brush and draw while paused. Roll the wheel to change size. Unsupported timber becomes a loose body when you release the mouse. |
| Axle | Click a loose body to pin it to the background. Click a different cell on that body to move the bearing, or the same cell again to remove it. |
| Link | Click a rigid part to use as a switch, then click a different part with an axle. Click the same switch twice to disconnect it. |
| Move / Duplicate | Click the destination to commit. A move keeps the original until the destination is valid. Duplicates can be placed repeatedly. |
| Rotate 90° | Rotate the selection or pending stamp clockwise, then click to place it. |
| Delete / Undo | Delete the selected rectangle. Undo remembers up to 12 lab edits. Switching experiments or resetting clears history. |
| Save part / Place | Save only the selection, then place it from the library. It carries material, velocity, body shape, spin and axles. |
| Spawn | Click clear space to mark where the miner's feet should go when a full scene is placed in Expedition. Click the flag again to remove it. |
| Save scene / Load scene | Save the full tank with its physics settings and optional spawn. Loading replaces the tank. Expedition uses its own physics settings. |

A linked switch releases one target axle when a rigid collision closes at 24 pixels per second or faster. Water pressure alone cannot trip it. Moving a part preserves its links. Include both ends in a saved part or duplicate to carry the connection into each copy. Fracturing a linked part breaks the connection.

The library reads versioned JSON files from `workshop/` in the launch directory. Each save creates a new numbered file. You can rename it with the app closed, keeping the `.json` extension. Reopening the editor or Prefabs refreshes the list. Save before using **Reset**, switching experiments or quitting. These files describe designs. They omit solver state, heat history and Expedition progress.

## The Sump

Click **Field kit** at the lower left to pause and travel or select any of the Lab's 33 particle types and its building and editing tools. **Standard** includes the original 27 particles, Prefabs and Place creatures. **Pack** shows the extra materials. Hover over a pack material, then click Water, Fire or Oil to test it in a separate tank. Click the material itself to equip it. Hold left click to paint. Click **Blast** to return to combat. Launch with `expedition.bat --kit --pack` to start in the test tank.

The mine is continuous. Fly up the winding shaft above the landing to reach daylight, or drop through the bridge to find the lower regions. Travel buttons restore health and keep changes to the world. The table gives the first travel destinations relative to the landing.

| Region | Y | What to look for |
| --- | ---: | --- |
| Pine Ridge | −616 | Open sky, rolling hills, timber pines with resin pockets and a mine entrance |
| The Sump | 0 | The original landing with timber structures, oil and powder |
| Rime Caves | 364 | Snow shelves, icicles, salt, brine and frost deposits |
| Bloom Vaults | 744 | Tall mushrooms, gel, elixir and spore beds |
| Caldera | 1124 | Basalt pillars, lava, ash and fuel gas |

New runs default to **Wide** until you select another zoom. Use the mouse wheel over the mine or click **−** and **+** below the view to switch between Wide (384 × 216), Mid (288 × 162) and Close (192 × 108). Close is the original view. You can change zoom while paused.

Walk with A/D or the arrow keys. Use W or Space to rise and S to descend. Hold the right button to fly toward the pointer. Click Hover for unlimited flight without gravity. Hold the left button to blast. The first solid along the shot takes the hit. Point at a pixel to inspect it below the view. Home returns to the landing without resetting the mine. Pause stops the simulation.

Click **Kick** to switch the left button between kicking and blasting. Aim at a nearby object and hold to repeat. Middle-click or hold E for a kick without changing modes. You can kick loose pieces of broken structures too.

The miner's headlamp follows the pointer. Aim at the crate on the left and kick it to move its shadow. Smoke, steam and water weaken the beam. Lamps, hot materials, sun dust, elixir, armed kegs, creatures and projectiles cast colored light. Only a shot from the miner draws a tracer.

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
| Bloom seeder | Bloom Vaults | Fires five spore shots that turn water into gel |
| Rime ram | Rime Caves | Charges through timber and scatters frost salt on death |

Water stops incoming projectiles. Hot shots turn a little water into steam. Each creature keeps its health and position when its chunk unloads. Kills last for the rest of the expedition.

Wounded creatures bleed. On death they leave clumps of meat and pools of blood that you can inspect, scatter with a blast or wash away. Pit ticks and crag oxen bleed red, razorwings violet, cinder eyes orange and spitcaps green. Blood quenches fire bolts. Sustained heat turns blood to steam and chars meat until it smokes.

The miner has 100 HP and gets a brief reprieve after each hit. Only creature attacks cost HP. Click **Home** to heal or **Return to landing** after defeat. Both preserve the mine and give you two seconds of protection.

### Saving and resuming

Expedition keeps one run per seed and world configuration. Launch `expedition.bat` to continue the default seed (37) or `expedition.bat --seed 123` to play another. A restored run starts paused. Click **Play** to continue.

- Expedition saves every **2 minutes of simulated play** by default. In Settings, choose **Off**, **2 min** or **5 min**. Paused time doesn't count. Autosaves wait for you to finish painting timber or revive the miner.
- **Field kit → Save** starts a background checkpoint and resets the timer. The Field kit shows progress and the last saved tick. Closing the window or exiting with Escape waits for any pending write and saves the latest state, even with autosave off. A forced termination loses changes since the last completed checkpoint.
- **Field kit → New run** asks for confirmation and starts the same seed from scratch. The next save replaces the old checkpoint. **Home** only returns you to the landing.
- Run `expedition.bat --no-save` for a fresh temporary world. Benchmarks, checks and captures also leave your saves alone.

The save includes explored chunks, particles, heat, creatures, projectiles, moving parts, damaged chains, links and the miner's state. Distant chunks freeze. When you return, timber resumes heating or cooling from its previous temperature. Older saves still load, though they cannot restore heat already lost during travel.

You can continue playing while Expedition writes and verifies the snapshot. Only one checkpoint runs at a time. If it fails, the game offers a retry. Large worlds can take longer to save and exit.

The files are `saves/37.strata` and, after a second save, `saves/37.bak` for the default seed and classic layout. Custom worlds use separate `saves/world-<key>` folders. If the latest file is missing or damaged, Expedition tries the backup. If the format is newer, both files fail validation or the seed is open in another window, the game offers to quit or play without saving. Keep both files and the corresponding asset pack when moving a run to another computer. The empty `.lock` file can stay in place.

### Exploring

Run `expedition.bat --seed 123` to explore a different mine. Try draining the reservoir on the right and cutting the bridge, or shoot down a suspended skip. The miner can stand on fallen pieces. Terrain generates in every direction from warped noise and scattered landmarks. Seeds are repeatable within Rust. The seed controls initial terrain. Motion and fracture can vary across runs.

The simulation follows the camera with a 9 × 9 grid of 80 × 60 chunks. This keeps a border of active terrain around even the widest view, so particles can move between chunks before they come into sight. Zooming leaves the same 720 × 540 area active. Each chunk reuses its collision geometry until its terrain changes.

Chunks leaving this window freeze. Expedition keeps recently unloaded terrain and particles compressed in memory so you can turn around without waiting for disk access. When the cache exceeds 8 MiB or 1,024 chunks, older chunks spill to temporary files. Checkpoints include both in-memory and disk-backed chunks. Detached bodies freeze in memory by their center chunk and retain their shape, motion and orientation. Smoke vents at the far edge. Other matter can accumulate there. Local wood heat outside the window is discarded.

## Performance monitor

Click the **fps** button in either app to show or hide the monitor. Drag its title to move it out of the way. You can also launch with `--profile`. In Expedition, click **Play** if the saved run starts paused.

Click **Dynamic lighting** at the bottom of the panel to compare the same scene with the lights on and off. The switch resets the timing history and saves your lighting preference. Watch **Pixel render** to see the CPU cost. Blast rings and sparks stay visible in both modes.

The chart keeps up to 132 running frames. **Hold** freezes the measurements while the simulation keeps going. Hover over a bar to inspect that frame's costs, particle count and number of simulation ticks. Move off the chart to see averages again. **Live** resumes recording and **Reset** clears the measurements. Pausing the simulation suspends recording.

- The white line marks 16.67 ms. Amber frames exceed that budget by more than half a millisecond. Red marks frames in which the clock discarded time. The chart clips bars above 100 ms. The reported p95, p99 and maximum include the full duration.
- **1.00x sim** means one simulated second per real second. **Queued** shows whole ticks waiting to run. **Dropped** is time the simulation discarded at the 12-tick backlog limit. The speed always covers the recorded window.
- Phase bars show milliseconds relative to the 16.67 ms budget. **Sim** includes every tick in the frame. **Streaming** includes chunk generation, cache access and terrain updates during travel. **Game & tools** includes player actions, creatures and simulation work outside the engine phases.
- **Pixel render** measures CPU drawing. **Upload / submit** measures the CPU call to update and submit the canvas. **Other / wait** includes controls, the monitor itself and time until the next frame. These measurements cannot isolate GPU execution time.

## Physics and verification

The simulation runs at 60 ticks per second with three particle substeps per tick. Each rendered frame can catch up by four ticks. Both modes have a 60,000-particle limit. A shift that would exceed that limit leaves the old window intact. Small splinters and stone chips become particles. Larger pieces transfer forces to and from the particle solver and can fracture on hard impacts. Sandbox stone can detach from boundary-connected terrain. Expedition bedrock stays static outside blast craters.

Run the following in the project root.

```powershell
cargo test --workspace --locked --release -- --test-threads=1
cargo test --locked --release --lib soak -- --ignored --nocapture
.\lab.bat --check
.\expedition.bat --check
.\expedition.bat --bench
.\expedition.bat --bench --paced
.\expedition.bat --bench --stream
.\expedition.bat --bench --save
.\expedition.bat --bench --unprofiled
.\expedition.bat --bench --overhead
.\lab.bat --stress 20
.\lab.bat --stress 60
```

The Expedition benchmark starts at X −344, Y −401 in Wide view. It measures hovering, repeated blasts, then diagonal flight while firing. A separate dam break releases 21,700 water particles in open sky. Each scenario reports CPU phase averages, frame time percentiles, shifts and simulated seconds per wall second. The flight path can vary slightly with impacts.

Use `--bench --stream` to isolate chunk loading and unloading. The camera explores 48 boundaries, returns along the same path, then crosses one boundary 48 times. The report separates crossing times from the slowest tick between crossings. Physics and rendering stay idle during this test.

Use `--bench --save` to measure snapshot capture and verified writes separately in temporary folders. It tests the flood and a run with 120 chunk crossings. Your regular checkpoints are untouched.

By default each sample includes one tick and one CPU render with no frame cap. The speed then measures throughput. Use `--paced` to target 60 Hz with the game's catch-up limit. Paced percentiles include sleep, while the over-budget count measures CPU work. Both modes exclude window presentation and GPU uploads. Use `--unprofiled` to skip detailed phase timers or `--overhead` for a paired timer cost estimate on two identical small tanks. The latter excludes drawing the monitor.

The optional soak test simulates a delayed sand pour and 30 further minutes of settling. The stress runs trigger five blasts over six seconds and report simulation time, frame rate and frame latency. Use `--test` with either launcher to render headless PNGs into `target/previews/`. Use `--capture` to capture the desktop interface and exit.
