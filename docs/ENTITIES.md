# Authoring creatures and prefabs

## Visual editor

Open **studio.bat** and click **Entities**. To jump to a specific creature or prop, select it under **Creatures**, **Animation** or **Props** in the asset browser. From source, you can also run `.\expedition.bat --entity-editor --animation` or `.\expedition.bat --entity-editor --props`. The roster supports scrolling and page arrows. Click the ends of a slider row for precise changes. Drag the slider for larger ones.

### Try a new creature

1. Select **Razorwing** and click **Create variant**. The editor assigns a stable ID. Click **Rename** to choose a display name. The new creature shares its source skin. Choose **Tint** to give it a different body color.
2. Select **Attack**, choose **Volley** and adjust the payload, number of shots and spread. Set **Range** and **Sight** under **Profile** to at least 80 for a clear shot at the initial target. Try **seed_dance** under **AI script** for evasive flight.
3. Drag the target in **Attack test**, watch the damage counter or right-click to detonate a blast. **Step** advances one simulation tick and pauses. Editing the definition restarts the trial. The target stands in for the miner and has unlimited health.
4. Choose **Habitat** to adjust slots in the default region pools. For layers with their own creature lists use the world editor after saving. To place a creature manually, restart Expedition and open **Field kit**, then **Place creatures**.

### Animate a skin

Select a pose and use the frame arrows to scrub it. **Copy frame** adds a frame after the current one. **Play clip** previews its timing. **Freeze** selects the displayed frame. Ticks run at 60 per simulated second. Offset moves the whole pose.

- **Base sprite** edits the body used by frames without overrides.
- **This frame** creates a local body override on the first stroke. Revert it to inherit the base again.
- **Limb layer** edits the layer chosen on the right. Select a layer first. Other frames can reuse it.

Choose a brush, then drag to paint. Right-drag erases. **W** and **H** resize the grid from its right and bottom edges. The same controls work on body shapes. A sprite can be up to 32 by 32 pixels. Resizing the art leaves the skin's collision box unchanged. Click a palette row for a six-digit RGB color. All variants with that skin share the art. A creature tint overrides the first three skin colors. Clearing the tint restores the palette.

### Build a machine

Open **Props** and try **Bloom press**. Click **Test** to drop the hammer, release the hatch and observe the water. Click a body to kick it or right-click to blast. **Edit design** restores the original arrangement.

Use **New design** for a platform or duplicate a design. **Block** draws rectangles of terrain or particles. **Add part** places the chosen part at its top left corner. **Move** selects or drags a part. **Remove** takes out a part or block. At least one block or part must remain. **Create part** adds a reusable definition and selects it for placement.

**Placement** controls position, spin, behavior scripts and release links. **Part settings** controls the reusable definition. Choose **Make this copy independent** before changing a single instance. Try a new material in **Frost capsule**. For a body, paint its shape or pin it to an axle. Script menus bind existing Rhai functions. See [scripting](SCRIPTING.md) to write new ones.

### Saving edits

The editor reads the same asset directory as the game. Missing files start from bundled defaults. **Undo** and **Redo** share up to 64 changes across tabs. Invalid edits leave the last valid design intact. **Save pack** validates the draft and replaces only changed JSON files. Each existing file gets a sibling `.bak` backup. Replacement is atomic per file. If another application changes a source file, reopen the editor before saving. Trials never open checkpoints. Restart other applications to use saved changes.

## Editing the files directly

The portable build includes `asset-pack/creatures.json` and `asset-pack/prefabs.json`. For a source build, copy either file from `assets` into `asset-pack` beside the launchers. Both apps also accept a directory through `STRATA_ASSETS`. The files use UTF-8 JSON with `"version": 1`. Restart after editing.

In a source checkout run `lab.bat --check-entities` to check materials, creatures and prefabs together. In the portable folder use PowerShell to check the exit code.

```powershell
& '.\Matter Lab.exe' --check-entities | Out-Host
$LASTEXITCODE
```

Zero means the pack loaded. A missing file uses its embedded version. If the entity definitions or their script bindings fail validation, a normal launch shows a warning and uses the embedded definitions and scripts. Use a temporary run to experiment with edits. Launch `expedition.bat --creatures --no-save` from source or `.\Expedition.exe --creatures --no-save` in the portable folder.

## Add a creature

Append this object to the `creatures` array. Separate array entries with commas. Choose **Field kit → Place creatures**, select **Salt moth**, click above a pool, then click **Done**.

```json
{
  "id": "SaltMoth", "name": "Salt moth", "skin": "Wing", "tint": "71cfef",
  "flies": true, "health": 25, "speed": 22, "sight": 82, "range": 68,
  "windup": 24, "cooldown": 108, "damage": 6, "hit_heat": 8,
  "residue": "Salt", "burst": 18,
  "attack": {
    "type": "volley", "material": "Frost", "speed": 78,
    "lifetime": 130, "count": 3, "spread": 0.15
  }
}
```

To spawn the moth naturally, append `"SaltMoth"` to `regions.Rime`. Each eligible new chunk rolls one of ten slots. Repeated IDs increase the chance of a species. Unfilled slots give no spawn. Terrain clearance, safe zones and the fixed introductory encounters still apply. Keep entries for Pines, Sump, Rime, Bloom and Caldera. A list can be empty.

Use cells for distances, cells per second for speeds and simulation ticks for timing. Sixty ticks take one simulated second. Material fields use IDs from `materials.json`, including added particles.

| Field | Meaning and range |
| --- | --- |
| `id`, `name` | Up to 64 creatures total. Use a unique ID of 1–40 ASCII letters, digits or underscores. Names fit 1–22 characters. |
| `skin`, `tint` | Keep the eight originals with matching IDs and skins. Variants reuse Tick, Ox, Wing, Eye, Spitter, Wisp, Puff or Drake. The skin determines sprite, animation, collision size, tissue colors and heavy knockback resistance. Optional tint uses six hex digits. Edit `registry.json` to change the shared art. |
| `flies`, `speed` | Use true for flight or false for ground movement. Pursuit speed is 1–95. |
| `sight`, `range` | Detection and attack distances, both 1–180. Cover blocks sight. Alert creatures can track farther. |
| `health`, `damage`, `hit_heat` | Health 1–1000, damage per hit 0–100 and damage from heat every 12 ticks 0–100. Zero heat damage gives immunity. |
| `windup`, `cooldown` | Delay before firing 1–300 and recovery 10–3600. |
| `residue`, `burst` | Optional particle left on death alongside blood and meat. Set burst to 1–100 for a spray. Omit burst for a small deposit. |

Choose one attack per creature. A **volley** has a material, speed 1–200, lifetime 1–600 and count 1–9. Optional spread is the angle between shots in radians, 0–1. Gravity 0–200 produces a lob when positive. Recoil 0–90 makes the shooter jump back. All three default to zero. Frost freezes water and hot shots turn it to steam. Etchant dissipates in water. Other cold projectiles leave their material in the pool.

For a **dash**, replace the attack object with the following.

```json
{"type":"dash","speed":82,"ticks":30,"aimed":false,"lift":12,"smash":true}
```

Use speed 1–120 and duration 1–300 ticks. Set `aimed` to true to follow the direction selected during windup. False charges horizontally. Optional `lift` adds upward velocity 0–90. Set `smash` for timber-breaking charges or `die` for a creature that dies on striking the miner. Both flags default to false. New attack types and collision families require Rust code.

### Creature tactics

Add `"brain": "seed_dance"` to a flying creature to try the Bloom seeder's spacing and evasive movement. The Rime ram uses `ram_rush` for ground movement. These functions live in `expedition.rhai`. Omit the field for built-in tactics. An attached brain decides when to request an attack. Range, line of sight, windup and cooldown still apply. See [Expedition scripts](SCRIPTING.md#expedition-scripts) for the available inputs and actions.

## Build a prop or machine

In `prefabs.json`, add the following entry inside the `parts` object, alongside `ice_bomb`.

```json
"seed_pod": {
  "type": "capsule", "material": "Spore", "count": 80,
  "kick": 75, "impact": 6, "blast": 0
}
```

Append a design to the `prefabs` array. In Expedition choose **Field kit → Prefabs**, find **Seed parcel**, place it and kick the capsule toward water. The Workshop library also loads these designs. Lab experiment 22 lays out designs in file order, skipping those that no longer fit. Move a design to the front to test it there. Set `"armed": true` and give it room to fall for automatic release.

```json
{
  "name": "Seed parcel", "size": [21,25],
  "blocks": [{"material": "stone", "at": [0,20], "size": [21,5]}],
  "parts": [{"id": "pod", "part": "seed_pod", "at": [6,11]}]
}
```

Positions are top-left cell coordinates relative to the design. Right and down increase X and Y. Sizes are width and height. Keep all occupied cells inside the design and avoid overlap. Each design needs a unique name up to 24 characters and a size from 3 × 3 to 320 × 180. Define up to 128 reusable parts and 1–64 designs. Each design accepts up to 256 rectangular blocks and 128 placed parts.

- Blocks use `stone`, `timber`, `wall`, `lamp` or a particle ID. Timber can detach when unsupported.
- A `crate` occupies 10 × 10 cells. A `keg` occupies 8 × 8 and can start armed.
- A `capsule` occupies 9 × 9. A kick arms it. Set kick speed 1–125 and impact threshold 1–120. Impact uses mass-adjusted closing speed. Blast radius 0–32 allows a gentle release at zero. Count 1–256 caps the spray. Blocked positions and the world particle limit can reduce it.
- A `weight` occupies 9 × 9. Set `links` to 1–3 for the number of kicks to sever it. Place solid terrain directly above its center, `length` cells above its top edge. Include the anchor when copying a chain.
- A `body` uses a rectangular `shape` array of equal-length rows. Use `#` for occupied cells and `.` for holes. Connect all cells along edges. Set `stone` to true for stone or omit it for timber. An optional `axle` must be on an occupied cell in shape coordinates. A placement can give a body initial `spin` from −30 to 30 radians per second.

For an impact switch, see **Bloom press**. Each placed part has its own local `id`. The plate's `"release": "hatch"` names another placement with an axle. A collision at 24 cells per second or faster releases the hatch. Copies receive independent links.

Add `"script": "flood_gate"` to a switch placement to let a Rhai function control the release. A scripted source owns its link. Experiment 22 shows ordinary designs and experiment 23 shows scripted ones. See [SCRIPTING.md](SCRIPTING.md) for inputs, actions and live editing in the Lab.

## Existing worlds

Keep IDs and skins stable for creatures in saved worlds, including unloaded chunks. Reordering is safe. Existing creatures retain their saved health, position and timers while using the current behavior. Older saves resolve creatures by their original skin. Restore a missing ID or its original skin to reopen an affected world. Keep material IDs and phases stable for payloads and shots too.

Placed machines keep their own parts, links and payload settings. Editing a design changes future placements. Placing a prefab replaces terrain and particles across the entire rectangle, including its empty cells. Creature placement leaves terrain intact. Expedition has no undo.
