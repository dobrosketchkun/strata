# Strata

Double-click run.bat or run .\run.bat from PowerShell. The first start can take a while as Taichi compiles kernels. Use .\run.bat --cpu for the CPU backend.

## The Sump

Double-click `expedition.bat` for a separate playable mine. Run `.\expedition.bat --seed 123` for a different layout or add `--cpu` to use the CPU backend.

Walk with A/D or the arrow keys. Hold W or Space to rise, S to descend, or hold the right mouse button to fly toward the pointer. Flight has unlimited fuel. Click **Hover** to stay airborne when you release the controls. Left-click to blast the first solid surface along your aim, or hold to keep digging. **Home** takes you back to the starting room with your changes intact.

Point at the mine to see the material name and color below the play area. The distant machinery and scenery are background, so open space reads as Air.

Try opening the water tank on the right, then cut the bridge so the water drains down the shaft. Beyond the landing, winding fissures and caverns contain sand seams, mineral pockets, broken viaducts, hanging skips, powder stores, flooded basins and pump houses. Try cutting the suspension beams above a skip or blasting a sluice beside a pool. The miner is invulnerable.

Unsupported timber falls as connected rigid pieces. You can stand on fallen beams, shoot them again, or break them with hard impacts. Small splinters become loose grains. Detached pieces freeze in memory when their center leaves the active window and resume with their orientation and velocity intact when you return.

The mine generates in every direction. A 6 by 7 window of 80 by 60 chunks simulates 480 by 420 pixels around the player, including a buffer beyond the 192 by 108 view. Smoke escapes at the distant outer boundary and still collects under solid ceilings. Other matter stops at that boundary. Unloaded chunks freeze and are stored in temporary files until you return. Quitting discards the expedition.

Run `.\expedition.bat --check` to verify movement, flooding, streaming and generation. Use `--test` to render the opening scene and a tank breach into `.cache`.

## Sandbox controls

Click a scene to load it and select a suggested brush. Use the arrows, scrollbar or mouse wheel over the experiment list to browse all thirteen scenes. Select Matter or Alchemy to switch palettes. Hover over a brush to read its effect.

Drag in the tank to paint. Right-drag chisels stone and timber. Erase removes matter cleanly. Use the Brush slider or the wheel over the tank to change the radius. Pause, Step and Reset are clickable. Step advances one physics tick and stays paused.

## Fixed containers

Choose Inert wall and drag to preview a straight segment. Release to place it. The longest drag axis determines orientation and the brush radius sets half the wall thickness. Only Erase removes these walls. Stone also stays fixed under sand and water, but can be cut, blasted or corroded.

## Experiments

| Scene | What to try |
| --- | --- |
| Breakwater | Blast both supports and chisel the falling deck. |
| Dam release | Cut a gap in the dam or light the oil. |
| Hourglass | Widen the throat and vary friction while sand falls. |
| Empty tank | Build a timber beam from stone. Unsupported wood falls when released. |
| Firebox | Light the gas under the roof. Try pouring lava onto water or snow. |
| Gold foundry | Pour elixir over sand in the left pan to make pink ore. Heat it with fire or lava for gold. Compare the finished grains with sand in water. |
| Bloom vats | Drop spores into water. The resulting gel spreads through water and releases fuel gas when heated. |
| Chain reaction | Light the red powder trail or pour water over a section to spoil the fuse. |
| Inversion | Wet the sky dust at the ceiling to make ordinary sand. |
| Breach | Pour etchant on a stone shelf. It consumes stone and timber until spent. Water neutralizes it. |
| Cold front | Frost salt turns water into snow and lava into rock grains. Heat melts the salt. |
| Settling tanks | Pour sand into matching tanks. The left tank is stone and the striped right tank is inert. Compare their response to Blast. |
| Deep tanks | Two stone tanks with equal interior dimensions and water volumes. Compare 2-pixel walls on the left with 8-pixel walls on the right. |

Start the foundry paused with .\run.bat --scene 6 --paused.

## Reactions

Snow clumps float on water and melt near fire or lava. Smoke drifts and collects under ceilings for 24 to 38 seconds. Steam condenses after 9 to 15 seconds. Oil needs roughly 0.3 seconds of sustained flame exposure to ignite. Burning oil feeds flames for 3 to 5 seconds per particle. Water quenches fire and can extinguish burning oil. Timber heats in local patches before material burns away.

Alchemy is fictional. Reactions use nearby particles every four physics ticks, with a separate corrosion pass every twelve ticks. Products can feed the next reaction.

## Implementation

- solver.py runs a Taichi grid search, density, forces and contact integration. The liquid model uses a compact SPH-style density kernel and a repulsive core. Sand uses damped contacts, capped sliding friction and drag. A softer sand-water contact allows fluid samples to move through the grain bed. Overlapping grains render over water with a wet tint regardless of pour order.
- solids.py stores the shape of each solid at one grain per pixel. It merges filled areas into collision rectangles and splits damage into elongated timber splinters or compact stone chips. Fine debris uses sand contacts and keeps its material color.
- world.py handles the Pymunk bodies and splits timber into connected components when cut. Particle collision impulses transfer back to bodies once per frame. Fire ignites oil, erodes nearby timber and produces vapor on water contact.
- main.py runs the pygame-ce interface. Water rendering fills small gaps. The simulation targets 60 fixed ticks per real second independently of rendering. Each tick runs three 1/180 second substeps in a single Taichi call. At 20 FPS the loop normally runs three ticks per frame. It allows up to four ticks per frame and retains up to 200 ms of backlog to keep input responsive after stalls. Sustained overload can still slow the simulation.

The world is 320 by 180 units. Collision rectangles span at most 5 by 5 grains. The particle budget is 60,000. Cells scan up to 192 particles or 40 collision rectangles. Excess neighbors are skipped. Dense piles can creep and fast bodies can leak particles. Stone cut away from boundary-connected terrain can fall. Independently painted stone platforms stay anchored. Hard impacts can fracture moving bodies of at least 50 grains. Stone is heavier. Timber withstands moderate landings and splits along its grain under hard impacts. Lightweight chips transfer less impact energy. Small fragments become loose grains. At 180 moving bodies, new chips become loose grains. The model does not calculate bending or fracture under sustained loads. Wind is a global force. Reactions use particle exposure timers and a coarse heat grid for wood. Smoke and steam are buoyant particles with local repulsion. There is no oxygen or air-pressure model. There is no chunk streaming or sleeping terrain conversion.

## Recreate and test

    uv venv --python 3.11 .venv
    uv pip install -r requirements.txt
    .venv\Scripts\python.exe check.py
    .venv\Scripts\python.exe main.py --test

The last command renders 100 frames using SDL's dummy driver and writes preview.png. Use --scene 2 or --scene 3 to change the benchmark.

For a longer settling test, run .\.venv\Scripts\python.exe check.py --soak. It adds a second pour after one simulated minute and checks grain depth and the exact stone outline every minute for another 30 minutes.

## Real-time stress test

Run .\run.bat --stress 60 or .\run.bat --stress 20 to render a six-second bridge collapse with five scripted blasts and the specified display cap. The dummy display excludes desktop presentation. Compare simulated seconds with elapsed seconds to check speed. The regular --test still runs a fixed number of frames uncapped.

## Level streaming experiment

Run level_lab.bat to open an independent water, sand and terrain test. Drag with Pan, or right-drag with any brush. Grid shows chunk edges. Dig through a floor, pan several screens away, then click Home to see the saved edit. Home moves the camera without resetting the simulation. Run .\level_lab.bat --check for the headless transfer and collision tests.

The lab maps a 160 by 90 viewport into the existing 320 by 180 solver. Twelve 80 by 60 chunks share one spatial grid. At a camera shift, particles in departing chunks are stored in local coordinates along with the terrain mask. Retained particles are translated in place in the shared coordinate system. Returning chunks restore their saved state. New chunks use deterministic generation. The active set is bounded. Inactive snapshots stay in RAM until exit and their time is frozen. Moving to a window above the particle limit is refused without losing data.

### Roadmap

1. Compare a waterfall and draining pool with a large fixed reference. The current outer solver boundary can still dam offscreen flows. Keep adjacent chunks active around moving matter and queue transfers to wake the next chunk before an exposed edge becomes a wall.
2. Track activity from particle motion, heat, blasts and edits. Sleep settled regions with hysteresis and wake neighbors on contact. Store heat and reaction timers. Define how far from the camera fire and gas should continue.
3. Give each moving body one world ID. Index it in every chunk it overlaps and keep the entire body active during a transfer. Include connected structural supports across seams in fracture tests.
4. Cache recent chunks in RAM under a byte budget. Persist changed chunks and entity records to versioned region files. Regenerate untouched terrain from the seed. Test revisits after process restart and profile frame time during fast camera motion.
