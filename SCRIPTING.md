# Script a machine in Strata

Open **Matter Lab → 23 · Signal works**. The left pump pours water onto a sensor. After 45 more simulation ticks the sensor drops the gate. In the middle, a fountain changes direction every second. On the right, the hammer strikes a plate and lights two flares.

Click **Editor → Script** to see the function attached to each part. The arrows select a function. Click a prop or rigid body to attach it. **Detach** followed by a click removes the function. **Undo** reverses the edit. Use **Test** to run a copy and **Back to edit** to restore the design. Reset the experiment before editing to start every timer at zero.

In Expedition, open **Field kit → Prefabs**. Try **Flood relay** in open space or place a **Fuse crate** near the miner. Kick the crate and move away. It trails sun dust for 90 active ticks before it bursts. A hard enough impact can break the crate and destroy its fuse.

## Change the behavior

In the portable folder edit `asset-pack/behaviors.rhai`. In a source checkout, first copy `assets/behaviors.rhai` to `asset-pack/behaviors.rhai` beside the launchers. Both apps also accept a pack directory via `STRATA_ASSETS`.

Append this function to the file and save it.

```rhai
fn snow_cannon() {
    if this.timer == 0 && this.state < 20 {
        this.emit("Snow", 12, 0, -10, 22, -80);
        this.timer = 15;
        this.state += 1;
    }
}
```

In **Editor → Script** click **Reload**, choose **snow_cannon** with the arrows and click the central fountain nozzle. Click **Test**. You should see twenty bursts of snow, four per second. To test a change, return to the editor, edit the file and click **Reload** again. Assigning a function resets the part's state. Reloading keeps its current state. Restart Expedition to pick up file changes.

To distribute the cannon in a prefab, add `"script": "snow_cannon"` to the nozzle placement in `prefabs.json`. Use a part with an axle to hold the nozzle in place. An entire placement might look like this.

```json
{"id":"jet", "part":"valve", "at":[43,101], "script":"snow_cannon"}
```

Restart after editing JSON. **Save part** and **Save scene** also preserve attached functions. Include both ends of a link in a selection. The function name travels with the design. Supply the script file with it.

## Available inputs

A public Rhai function with no parameters runs once per active simulation tick, after physics. Use the bound object `this`. Functions return unit. The engine ignores file-level statements. Use local variables for temporary calculations. Integer distances and speeds are rounded to the nearest whole unit. There are 60 ticks per simulated second.

| Expression | Meaning |
| --- | --- |
| `this.age` | Successful ticks so far, starting at zero |
| `this.state` | Writable signed integer, initially zero |
| `this.timer` | Writable nonnegative integer. Counts down by one before each later call and stops at zero |
| `this.kicked` | The miner kicked this body since the last call |
| `this.impact` | Highest closing speed of any new collision this tick, in cells per second |
| `this.player` | Distance to the miner's center, or −1 in the Lab |
| `this.near("Water")` | At least one particle of this material lies within ten cells of the part's center |
| `this.pinned` | The part has an axle |
| `this.linked` | Its linked target is active and has an axle |

## Actions

Actions use the part's position and orientation at the start of the call. Positive local X points right and positive local Y points down on an unrotated part. Scripts see the same world snapshot. After evaluation, the engine processes each successful batch in object ID order.

| Call | Effect |
| --- | --- |
| `this.emit("Water", 10, 0, 9, 0, 40)` | Material ID, count 1–32, local X/Y offsets within ±48 cells, then local X/Y speeds within ±120 cells per second. Particles inherit the emitter's velocity. Blocked positions and the world particle limit can reduce the count. |
| `this.release()` | Drop the linked target's axle. Use **Link** or the placement's `release` field. A scripted source controls its own link. An ordinary source releases it on impact at speed 24 or higher. |
| `this.impulse(0, -900)` | Apply a local impulse at the body's center. Each component can range from −10000 to 10000. Heavier bodies accelerate less. |
| `this.remove()` | Remove this body. Later queued effects can use its last position. |
| `this.blast(14)` | Blast around the center with radius 1–20 cells. This can break the source. |

## Checks and limits

From source use `run.bat --check-scripts` to validate the pack and exercise each handler with idle and triggered inputs. In the portable directory use PowerShell.

```powershell
& '.\Matter Lab.exe' --check-scripts | Out-Host
$LASTEXITCODE
```

Zero means the checks passed. Use **Test** for timing, interactions and branches that depend on later ticks. **Reload** rejects errors and missing functions used by the prefabs, current design or undo history. The previous program keeps running. At startup a missing override uses the bundled file. An invalid entity pack falls back to the bundled set.

- A runtime error discards the call's state changes and pending actions. That instance stops. Its error appears in the preview. Fix the script and reload in the editor. The console gives the full error.
- Each function call allows 1,000 operations, eight call levels and four actions. Up to 64 active bodies run scripts per tick. Extra instances stop with a warning. Source files can contain up to 64 functions and 64 KiB. Use function names of up to 40 ASCII letters, digits or underscores beginning with a letter or underscore.
- The runtime exposes arithmetic, logic, iteration and the part interface. Use packs you trust. These limits guard against common mistakes. Scripts have no direct access to Rust world objects.
- Dormant chunks freeze script clocks. Checkpoints and Workshop designs store the function name, age, state, timer and pending kick. Each copy has independent state. Restore missing functions before opening a saved world. Scripts end when their part breaks into fragments.
- This interface currently covers rigid parts and props. Creature steering and new physics rules still require Rust.
