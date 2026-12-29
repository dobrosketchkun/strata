# Strata

Strata is a Rust engine for 2D worlds made of particles and destructible solids. Use Studio to build a world, Matter Lab to experiment with materials and machines, and Expedition to explore it.

## Start here

| App | Windows checkout | [Portable Windows build](docs/PORTABLE.txt) |
| --- | --- | --- |
| [Strata Studio](docs/STUDIO.md) | `studio.bat` | `studio.bat` |
| [Matter Lab](docs/GUIDE.md#matter-lab) | `lab.bat` | `Matter Lab.exe` |
| [Expedition](docs/GUIDE.md#the-sump) | `expedition.bat` | `Expedition.exe` |

**Windows** is the only platform tested so far. Double-click a launcher in the project root with stable Rust installed, or extract `dist/Strata-Windows-x64.zip` into a writable folder for the portable build. Both previews run silently.

**Linux and macOS** may work from source. With stable Rust installed, run the command for your app from the repository root. See the [user guide](docs/GUIDE.md#run-the-apps) for Linux display requirements and how to pass launch options.

```sh
cargo run --locked --release --bin expedition -- --studio  # Strata Studio
cargo run --locked --release --bin main                    # Matter Lab
cargo run --locked --release --bin expedition              # Expedition
```

**First project** — open Studio, click **New project**, choose a biome and click **Playtest**. Click an asset to edit it. **Play draft** lets you try unsaved changes in a temporary world.

## Gameplay video

https://github.com/user-attachments/assets/43dfc263-120b-46c6-aae6-816cdd5e6b66

## Screenshots

Click any screenshot to open it at full size.

| Expedition · The Sump | Matter Lab · Light gates |
| :---: | :---: |
| [![A blast tears through the floor between sand and water tanks in a torchlit cavern](docs/images/expedition-sump.png)](docs/images/expedition-sump.png) | [![Lava, sun dust and elixir pour from three hoppers into separate pools](docs/images/lab-light-gates.png)](docs/images/lab-light-gates.png) |

| Strata Studio · Project browser | World editor · Amber Refinery |
| :---: | :---: |
| [![Studio shows a Pine Ridge terrain preview beside the material browser](docs/images/studio-projects.png)](docs/images/studio-projects.png) | [![A map of the refinery with tanks, encounter markers and terrain controls](docs/images/world-amber-refinery.png)](docs/images/world-amber-refinery.png) |

| Material editor · Moon ink | Entity editor · Puffball animation |
| :---: | :---: |
| [![Moon dust reacts with water in the mixing chamber to produce moon ink](docs/images/material-moon-ink.png)](docs/images/material-moon-ink.png) | [![A Puffball sprite on the pixel grid beside its idle animation preview and palette](docs/images/entity-puffball.png)](docs/images/entity-puffball.png) |

## Guides

- [App controls and Cargo commands](docs/GUIDE.md) · [Workshop](docs/GUIDE.md#workshop) · [Saving and resuming](docs/GUIDE.md#saving-and-resuming)
- [World generation](docs/WORLDGEN.md) · [Materials](docs/MATERIALS.md) · [Creatures, animation and props](docs/ENTITIES.md)
- [Abilities and events](docs/ABILITIES.md) · [Rhai scripting](docs/SCRIPTING.md)
- [Engine architecture and roadmap](docs/ENGINE.md) · [Tests and benchmarks](docs/GUIDE.md#physics-and-verification) · [Build a Windows ZIP](docs/GUIDE.md#build-a-portable-zip)

## Repository layout

| Folder | Contents |
| --- | --- |
| [engine/](engine/) | Headless simulation crate and a [minimal working example](engine/examples/sluice.rs) |
| [src/](src/) | Desktop apps, editors, rendering and gameplay |
| [assets/](assets/) | Bundled world, entity and gameplay definitions |
| [tests/](tests/) | Integration tests |
| [tools/](tools/) | Packaging script and optional audio check |
| [docs/](docs/) | Guides and technical reference |

Local projects, exports, saves, settings, Workshop designs and asset overrides stay outside version control.
