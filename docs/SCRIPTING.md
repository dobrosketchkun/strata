# Scripting in Strata

For creature tactics, player abilities and world events, jump to [Expedition scripts](#expedition-scripts).

## Script a machine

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

From source use `lab.bat --check-scripts` to validate the pack and exercise each handler with idle and triggered inputs. In the portable directory use PowerShell.

```powershell
& '.\Matter Lab.exe' --check-scripts | Out-Host
$LASTEXITCODE
```

Zero means the checks passed. Use **Test** for timing, interactions and branches that depend on later ticks. **Reload** rejects errors and missing functions used by the prefabs, current design or undo history. The previous program keeps running. At startup a missing override uses the bundled file. An invalid entity pack falls back to the bundled set.

- A runtime error discards the call's state changes and pending actions. That instance stops. Its error appears in the preview. Fix the script and reload in the editor. The console gives the full error.
- Each function call allows 1,000 operations, eight call levels and four actions. Up to 64 active bodies run scripts per tick. Extra instances stop with a warning. Source files can contain up to 64 functions and 64 KiB. Use function names of up to 40 ASCII letters, digits or underscores beginning with a letter or underscore.
- The runtime exposes arithmetic, logic, iteration and the part interface. Use packs you trust. These limits guard against common mistakes. Scripts have no direct access to Rust world objects.
- Dormant chunks freeze script clocks. Checkpoints and Workshop designs store the function name, age, state, timer and pending kick. Each copy has independent state. Restore missing functions before opening a saved world. Scripts end when their part breaks into fragments.

## Expedition scripts

The [ability editor](ABILITIES.md) stores visual actions under an optional `visual` object in each entry of `expedition.json`. When present, the entry uses its ordered effects and trigger. Its `script` field remains the ID for checkpoints. Without `visual` the ID names a function in `expedition.rhai`. See Glacier bolt and Second wind in the bundled pack.

Open **Field kit → Powers**. Switch on **Cave dust**, then click **Ember drill**. Aim at a wall underground and hold left click. The drill cuts into the first obstacle and sprays fire. Sand falls above the miner after each blast. Click **Blast** on the bottom bar to return to the ordinary weapon. The event stays on until you switch it off in Powers.

### Add a Sand fan

Use the portable `asset-pack` directory. From source, copy `assets/expedition.rhai` and `assets/expedition.json` into `asset-pack` beside the launchers first. Append this function to `expedition.rhai`.

```rhai
fn sand_fan() {
    this.jet("Sand", 16, 78);
    this.timer = 9;
}
```

In `expedition.json`, add a comma after the last entry of `abilities`, then insert this object before the closing bracket.

```json
{"name":"Sand fan", "script":"sand_fan", "hint":"Throw sixteen grains toward the pointer every nine ticks."}
```

Restart Expedition after editing these files. From source, run `expedition.bat --check-scripts` and then `expedition.bat --powers --no-save`. In the portable folder use PowerShell.

```powershell
& '.\Expedition.exe' --check-scripts | Out-Host
& '.\Expedition.exe' --powers --no-save
```

Click the right arrow next to **Abilities** to find **Sand fan** on page two. Equip it and fire over an open pool. The sand should sink. Solid cells can block the nozzle.

### Bind a function

- **Abilities** run when the miner aims and the cooldown reaches zero. Set `this.timer` to the delay between casts in ticks. Every ability cools down independently, even while unequipped. Holding left click repeats the cast. An unset timer permits a cast every tick.
- **World events** run once per simulation tick after combat while enabled and the miner is alive. Add entries to `events` using the same fields as abilities. Events see the same inputs before their actions run in activation order. Switching an event off discards its state.
- **Creature brains** run once per active creature update. Set `"brain": "seed_dance"` on a creature in `creatures.json` to try evasive flight. The script chooses when to request an attack. Without a steering request the creature uses its ordinary movement. Leaving out the brain gives built-in attack decisions too.

Use version 1 of `expedition.json`. Each list supports up to 24 entries with unique function names within the list. Display names allow 22 characters and hints allow 90. The engine checks each binding with two sets of sample inputs at startup. Exercise later branches in a temporary world.

### Inputs and actions

Each instance has its own writable `this.state` and nonnegative `this.timer`. For creatures and events the timer decreases by one before each call until it reaches zero. Check it in the script when you want a delay. `this.age` counts successful calls, so for abilities it counts casts. `this.tick` is the world clock. There are 60 simulation ticks per second.

| Available to | Additional fields on `this` |
| --- | --- |
| All | `health` and `grounded` refer to the creature for a brain and the miner otherwise. |
| Brains and abilities | `dx`, `dy` and `distance` describe the target relative to the actor's center in whole cells. Abilities target the pointer. Creatures target the miner, the last sighting or home. |
| Brains | `visible` reports sight of the miner. `ready` includes sight, range, movement state and attack cooldown. |
| Abilities and events | `region` is the biome ID from [world.json](WORLDGEN.md), such as `"Rime"` or `"Amber"`. |
| Events | `entered` is true on the first tracked tick or a change of biome. `blasts` counts blast events this tick. `kills` counts creature deaths and `hurt` counts miner health lost during the wildlife update. |

Offsets and speeds use world axes, positive right and down. Speeds are in cells per second, with each component limited to ±120.

| Available to | Example | Effect |
| --- | --- | --- |
| All | `this.emit("Glow", 8, 0, -8, 0, -20)` | Emit 1–32 particles at an offset within ±48 cells of the actor's center, with the given velocity. |
| Brains | `this.steer(20, -35)` | Request movement within the creature's speed limit. Ground creatures can jump with negative Y while grounded, up to 70 cells per second. |
| Brains | `this.attack()` | Begin the configured windup if ready. Attacks retain their usual timing and collision rules. |
| Abilities | `this.jet("Frost", 14, 100)` | Spray 1–32 particles along the aim direction. |
| Abilities | `this.projectile("Frost", 145, 62, 22, 4, 32, 110)` | Launch a material payload. Arguments after the material are speed (1–240), gravity (−160 to 160), direct damage (0–100), blast radius (0–20), count (1–32) and fuse (1–300 ticks). |
| Abilities | `this.strike(7)` | Blast the first obstruction or the aim point with a radius of 1–20 cells. |
| Abilities | `this.boost(82, -105)` | Launch the miner. Gravity and collisions continue during 12 ticks of momentum before movement controls resume. |
| Abilities and events | `this.heal(12)` | Restore 1–100 health, capped at 100. |
| Abilities and events | `this.guard(32)` | Grant damage protection for 1–300 ticks, keeping any longer protection already in effect. |

The operation and action limits above apply to each call. A failed call loses its pending actions and state changes. That instance stops and a creature falls back to its built-in tactics. Fix the file and restart. New types of attacks and physics rules still require Rust.

Checkpoints keep equipped and previously used abilities, cooldowns, enabled events and creature brain state, including dormant creatures. Keep the named functions and power entries with your saves. A missing binding can prevent loading. Older checkpoints start with Blast and events off. Creatures without a saved brain adopt the current definition on their next update.
