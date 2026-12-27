# Strata

Double-click run.bat or run .\run.bat from PowerShell. The first start can take a while as Taichi compiles kernels. Use .\run.bat --cpu for the CPU backend.

## Try these

- F1 Breakwater. Blast both pillars near their midpoints. Cut the falling deck again with right drag. Pause and use period for single steps.
- F2 Dam release. Put fire on the violet oil, then erase a gap low in the timber dam. Watch the water push the loose timber.
- F3 Hourglass. Change friction or cohesion while grains flow. Erase part of the funnel.
- F4 Empty tank. Paint stone, then drag timber outward from it. Timber with no four-connected path to stone or the floor drops on mouse release.
- F5 Firebox. Watch the oil pan ignite, light the green cloud under the left roof, then pour lava into the water and snow. Start paused with .\run.bat --scene 5 --paused.

## Reactions and brushes

Hover over any brush for a hint. The original number keys still work.

| Key | Brush | Behavior |
| --- | --- | --- |
| Q | Smoke | Drifts with the wind, pools under roofs and fades after 24 to 38 seconds |
| W | Steam | Rises quickly and condenses into water after 9 to 15 seconds |
| E | Fuel gas | Rises, accumulates and ignites after brief heat exposure |
| L | Lava | Melts snow, boils water, ignites fuel and cools into rock grains in sustained contact with water |
| N | Snow | Cohesive grains that melt under heat |
| C | Chisel | Splits timber and stone with debris |

Oil needs roughly 0.3 seconds of continuous flame exposure to ignite. Burning oil feeds flames for 3 to 5 seconds per particle. Water quenches fire and can extinguish burning oil. Timber heats in local patches before material burns away.

Left drag paints. Right drag chisels a solid into physical fragments. Tool 8 still removes matter cleanly. Wheel changes brush radius. Keys 1 through 8 select water, sand, oil, fire, stone, timber, blast and erase. Space pauses, R reloads the scene and slider defaults, Escape exits.

## Implementation

- solver.py runs a Taichi grid search, density, forces and contact integration. The liquid model uses a compact SPH-style density kernel and a repulsive core. Sand uses damped contacts, capped sliding friction and drag.
- solids.py stores the shape of each solid at one grain per pixel. It merges filled areas into collision rectangles and splits damage into elongated timber splinters or compact stone chips. Fine debris uses sand contacts and keeps its material color.
- world.py handles the Pymunk bodies and splits timber into connected components when cut. Particle collision impulses transfer back to bodies once per frame. Fire ignites oil, erodes nearby timber and produces vapor on water contact.
- main.py runs the pygame-ce interface. Water rendering fills small gaps. The simulation targets 60 fixed ticks per real second independently of rendering. Each tick runs three 1/180 second substeps in a single Taichi call. At 20 FPS the loop normally runs three ticks per frame. It allows up to four ticks per frame and retains up to 200 ms of backlog to keep input responsive after stalls. Sustained overload can still slow the simulation.

The world is 320 by 180 units. Collision rectangles span at most 5 by 5 grains. The particle budget is 60,000. Cells scan up to 48 particles or 40 collision rectangles. Excess neighbors are skipped. Dense piles can creep and fast bodies can leak particles. Stone cut away from boundary-connected terrain can fall. Independently painted stone platforms stay anchored. Hard impacts can fracture moving bodies of at least 50 grains. Stone is heavier and has a higher impact threshold than wood. Lightweight chips transfer less impact energy. Small fragments become loose grains. At 180 moving bodies, new chips become loose grains. The model does not calculate bending or fracture under sustained loads. Wind is a global force. Reactions use particle exposure timers and a coarse heat grid for wood. Smoke and steam are buoyant particles with local repulsion. There is no oxygen or air-pressure model. There is no chunk streaming or sleeping terrain conversion.

## Recreate and test

    uv venv --python 3.11 .venv
    uv pip install -r requirements.txt
    .venv\Scripts\python.exe check.py
    .venv\Scripts\python.exe main.py --test

The last command renders 100 frames using SDL's dummy driver and writes preview.png. Use --scene 2 or --scene 3 to change the benchmark.

## Real-time stress test

Run .\run.bat --stress 60 or .\run.bat --stress 20 to render a six-second bridge collapse with five scripted blasts and the specified display cap. The dummy display excludes desktop presentation. Compare simulated seconds with elapsed seconds to check speed. The regular --test still runs a fixed number of frames uncapped.
