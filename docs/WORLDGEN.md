# Authoring Expedition worlds

Open **studio.bat**, select the **amber** layout, choose **Amber Refinery** as the start biome and click **Playtest**. For a persistent campaign, run `.\expedition.bat --world amber --kit` from source or `.\Expedition.exe --world amber --kit` in the portable folder and choose **Amber Refinery** in the Field kit. The left still holds resin and sun dust. The right separator contains gold and oil. Shoot through the timber below either tank to release the contents. Visit Pine Ridge and come back to see the damage persist. The arrows under the destinations turn the page.

## Visual editor

Open **studio.bat** and click **World**. The editor opens the selected layout. For a first experiment use the arrows at the top to select **amber**. You can also run `.\expedition.bat --world-editor --world amber --seed 37`. Use `--templates` to open the painter or `--population` to open the population tables.

### Try a new structure

1. Select **Amber Refinery**. Click **Paint templates**. Use the arrows to choose **still**, then click **Duplicate**. Accept the suggested ID or type a new one.
2. Select **Water** and drag a rectangle over part of the resin. Select **Lift rectangle** and click the water to reveal the resin again. **Undo** brings the water back. Right-click a painted cell to sample the material.
3. Click **Back to world**. The copy follows your pointer. Click in open space away from the flag to place it. Each placement references the template. Future changes to that template appear at all of its placements.
4. Click **Creature**, choose a creature with the arrows and click to place a fixed encounter. **Markers** shows gold circles at building origins and pink circles at encounter centers. Right-click a circle to remove that placement.
5. Click **Save world**, return to **Projects**, select **amber** and start a playtest at **Amber Refinery**. To make the regular Expedition launcher use this layout, edit **Current pack** and click **Set default** before saving.

### Playtest a draft

Click **Playtest** on the map or in the template painter. Expedition opens in the same window at the selected layer's flag, using the current seed and all unsaved edits. A template needs a placement to appear in the world. To start near a distant structure, click **Pick start** below the map and click open space. The outline marks the miner's body with the feet at the pointer. If the start is blocked, choose another spot.

- Hold right click to fly. Click the timber under a tank to blast it. Open **Field kit** to travel, switch tools or place enemies. **Home** and **Revive** return to your test start and keep the damage.
- **Step** runs one simulation tick and pauses. Click it repeatedly to inspect a reaction or click **Play** to resume. **Reset** regenerates the same draft at the same start, including any chunks visited during the test.
- **Back to editor** discards the entire run and restores the editor view with its history intact. Tests leave checkpoints, saved settings and world files alone. Use **Save world** in the editor to keep design changes.

To open a test directly, run `.\expedition.bat --world-editor --world amber --playtest`. Add `--paused` to inspect tick zero.

### Navigate and edit

- In **Pan** mode drag the map. Scroll over the map to zoom around the pointer. The zoom buttons work without a wheel. **Grid** shows chunk boundaries. **Recenter** returns to the selected layer's arrival flag. Change the seed with the arrows or click its number. The map shows the initial generated state, including props and creatures. Click **Playtest** for movement, reactions and combat.
- **Copy** creates a layout with the same biome IDs. A biome definition is shared by every layout that uses it. For independent changes, choose **New layer** and create a copy of the selected deep layer. You can also insert an existing biome absent from this layout. **Up** and **Down** reorder the deep layers. **Remove** takes the layer out of the layout and retains its definition for reuse. Pines and Sump stay at the top.
- **Terrain** controls depth, cave scales, passage width, pocket threshold and ore width. A higher pocket threshold gives fewer natural deposits. Release a slider to regenerate. The arrows above the sliders choose a deep layer's visual style. Click **Name** or **Guide** to edit the Field kit text. Click **Rock** or **Rim** to enter a six-digit RGB color. An empty color restores the style's default.
- In **Population**, use the upper arrows to switch between deposits, natural pockets, random structures, creatures and props. The lower arrows choose an item to add. Click an existing item to remove one occurrence. Repeat entries for more frequent picks. A new template starts with a timber beam and appears in the random structure choices as soon as you create it.
- The template painter uses up to 128 overlapping rectangles. The small teal square marks the origin. The brighter blue **Air** brush cuts away existing terrain. Untouched cells preserve the terrain underneath. To replace the last rectangle, draw its replacement first. **Undo** and **Redo** track up to 64 edits across layouts and templates.

### Saving a draft

The editor reads `asset-pack/world.json` or starts with the bundled world if the file is absent. `STRATA_ASSETS` selects another pack directory. Saving checks all layouts at the preview seed, including each arrival window's particle budget and the miner's clearance. Check other seeds and encounter positions yourself. The editor preserves the previous file as `world.json.bak` and replaces the pack atomically. It refuses to overwrite an external change. Closing with unsaved edits offers **Keep editing**, **Discard** or **Save and close**.

The editor never opens a player checkpoint. The save compatibility rules below still apply when you launch Expedition.

## Add a biome in JSON

In the portable folder edit `asset-pack/world.json`. From source, copy `assets/world.json` into `asset-pack` beside the launchers first. `STRATA_ASSETS` also accepts a pack directory. Save as UTF-8 and restart Expedition after editing.

Add the following entry to the `biomes` object, with a comma between entries.

```json
"SaltWorks": {
  "style": "Sump",
  "name": "Salt Works",
  "guide": "Open the bins to wash salt into the brine",
  "height": 420,
  "scale": [120, 42],
  "opening": 0.13,
  "pocket_threshold": 0.76,
  "ore_width": 0.18,
  "rock": "394859",
  "rim": "c3eef3",
  "deposits": ["Salt", "Brine", "Water", "Snow"],
  "structures": ["bridge", "salt_bin", "salt_bin"],
  "landmarks": [["salt_bin", -90, -18], ["salt_bin", 104, -18]],
  "props": ["crate", "weight"],
  "creatures": ["Wisp", "Wing", "Wing"],
  "encounters": [["Eye", 82, -58]]
}
```

Add this entry to the top-level `structures` object. Each rectangle paints over earlier ones. The final layer places a lamp above the bin.

```json
"salt_bin": [
  {"paint":"air",   "at":[-27,-29], "size":[54,47]},
  {"paint":"rock",  "at":[-26,18],  "size":[52,14]},
  {"paint":"wood",  "at":[-20,-14], "size":[40,32]},
  {"paint":"Brine", "at":[-17,4],   "size":[34,11]},
  {"paint":"Salt",  "at":[-17,-11], "size":[34,12]},
  {"paint":"lamp",  "at":[-2,-17],  "size":[4,3]}
]
```

Add `"salt": ["SaltWorks", "Rime", "Caldera"]` to `layouts`. Run the checks below and choose **Salt Works** in the Field kit. Set `"default": "salt"` to open that world from the normal launcher.

| Task | Source | Portable PowerShell |
| --- | --- | --- |
| Validate the pack and visit each arrival point | `expedition.bat --check-world --world salt` | `& '.\Expedition.exe' --check-world --world salt \| Out-Host` |
| Try a fresh, temporary run | `expedition.bat --world salt --kit --no-save` | `& '.\Expedition.exe' --world salt --kit --no-save` |
| Render every destination to `target/previews` | `expedition.bat --world salt --test` | `& '.\Expedition.exe' --world salt --test \| Out-Host` |

The check prints the world key, arrival coordinates and active particle and creature counts. Exit code zero means all travel points worked on the selected seed. Try other seeds with `--seed 119`. Check the pictures for blocked paths, accidental overlap and creatures embedded in structures. The check cannot visit every chunk of an infinite world.

## Layers and caves

Use version 1. Layouts, biomes and structures use IDs of 1–32 ASCII letters, digits or underscores. Define up to 32 layouts, 32 biomes and 64 custom structures. Choose a layout with `default` or override it with `--world`.

Every world starts with **Pines** above **Sump**. Keep these two IDs and their styles. The surface follows `ground` (−3000 to −300). Pines ends 75 cells below that reference elevation. The Sump contains the landing at (144, 96). Below `deep_start` (245–2000), the selected list of 1–18 distinct deep biome IDs repeats indefinitely. A deep biome has a `height` of 260–3000 cells. Its travel site lies at X 144, ten cells below the midpoint of its first occurrence. Landmarks and encounters appear at that first site. Random structures, deposits and population rules continue through later repetitions.

| Field | Meaning |
| --- | --- |
| `style` | Selects the backdrop, site features and default creature pool. Deep styles include Sump, Rime, Bloom and Caldera. Multiple IDs can use one style. Rhai reads the ID through `this.region`. |
| `name`, `guide` | Field kit label and hover hint, up to 22 and 90 characters. |
| `rock`, `rim`, `icon` | Optional six-digit RGB colors for stone and exposed edges, and seven rows of 7-bit icon pixels. |
| `scale` | Horizontal and vertical noise scales, 10–400 cells each. Larger X stretches caves sideways. |
| `opening` | Width of winding passages, 0–0.5. Larger values cut away more rock. |
| `pocket_threshold` | Noise cutoff for particle pockets, 0.5–1.2. Lower values generate more particles. |
| `ore_width` | Width of solid ore seams, 0–1. Zero removes them from the noise layer. |
| `deposits` | 1–7 particle IDs for deposits and containers. Deep sites have one mineral pocket per entry. |
| `pockets` | Optional 1–24 particle IDs for natural pockets. Defaults to `deposits`. Repetition gives a material a larger share. |

## Structures and encounters

- A biome's `structures` table holds up to 24 weighted choices. Repeat a name to increase its frequency. Use an empty list to disable random buildings. Built-in choices are `pool`, `terraces`, `bridge`, `hoist`, `dam`, `tower` and `grotto`. The landing is reserved. Each random location uses a seed and world coordinates for position, rank, selection and mirroring. Adjacent chunks render their own portion of the same structure.
- A custom structure contains 1–128 rectangles. Each `at` is an upper-left offset from the structure origin. Positive X points right and positive Y points down. Use positive integer sizes within X −72 through 72 and Y −66 through 66. Paint `air`, `wood`, `rock`, `ore`, `lamp`, `wall` or a particle ID from `materials.json`. Case matters. For example, `Ore` is a particle and `ore` is solid.
- Optional `landmarks` place up to 24 custom structures at fixed offsets from the travel site, after natural generation. These keep their authored orientation. Keep the anchor at least 77 cells away horizontally or 80 vertically. Fixed offsets may extend up to 4096 cells per axis.
- `encounters` place up to 32 creatures from `creatures.json` at fixed offsets. Leave at least 16 cells of horizontal or vertical separation from the miner. Account for the size of each creature when planning clear space.
- A chunk without fixed encounters rolls one of ten slots for wildlife. Optional `creatures` lists up to ten IDs. Omit it to use the style's pool from `creatures.json`. A separate roll uses five `props` slots for `crate`, `keg` or `weight`. Unfilled slots yield nothing. Both rolls use the biome at the chunk center. Random placements need free space and skip protected arrival areas.
- Structures are terrain and particles. Timber breaks using normal physics. The Workshop handles articulated machines and scripted prefabs. Backdrop art, terrain algorithms, shafts and the starter landing still live in Rust.

## Saves and errors

The original classic layout keeps `saves/<seed>.strata`. Other layouts and changes to active generation settings use `saves/world-<key>/<seed>.strata`. Restoring the previous pack and layout reopens the earlier run. Cosmetic edits, reformatting, and changes to unused layouts or unused structures preserve the key. Keep the corresponding asset files with saves. Editing creature definitions, scripts or material physics follows their own compatibility rules.

A missing world file uses the embedded pack. A malformed file on a normal launch shows a warning and opens a temporary classic run. Explicit layout selection and `--check-world` report errors and exit. Dense pockets and large liquid tanks can exhaust the 60,000-particle budget and block travel. Raise `pocket_threshold` or reduce the filled area if that happens.
