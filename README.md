# Strata

Strata is a Rust engine for 2D worlds made of particles and destructible solids. Use Studio to build a world, Matter Lab to experiment with materials and machines, and Expedition to explore it.

## Start here

| App | Windows checkout | [Portable Windows build](docs/PORTABLE.txt) |
| --- | --- | --- |
| [Strata Studio](docs/STUDIO.md) | `studio.bat` | `studio.bat` |
| [Matter Lab](docs/GUIDE.md#matter-lab) | `lab.bat` | `Matter Lab.exe` |
| [Expedition](docs/GUIDE.md#the-sump) | `expedition.bat` | `Expedition.exe` |

Double-click a launcher in the project root. Source builds need stable Rust. For the portable build, extract `dist/Strata-Windows-x64.zip` into a writable folder. Both previews run silently.

**First project** — open Studio, click **New project**, choose a biome and click **Playtest**. Click an asset to edit it. **Play draft** lets you try unsaved changes in a temporary world.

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
