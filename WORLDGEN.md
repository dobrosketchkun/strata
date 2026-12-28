# Authoring Expedition worlds

Double-click **amber.bat** and choose **Amber Refinery** in the Field kit. The left still holds resin and sun dust. The right separator contains gold and oil. Shoot through the timber below either tank to release the contents. Visit Pine Ridge and come back to see the damage persist. The arrows under the destinations turn the page.

## Add a biome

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
