# Strata Studio

Open **studio.bat** from a writable Strata folder. From source, run `cargo run --locked --release --bin expedition -- --studio`.

## Try a change

1. Click **New project** and accept the suggested name. This starts with the bundled definitions. **Duplicate pack** makes a copy of the selected pack instead.
2. Choose a layout, seed and start biome. The picture shows terrain generated from that world. Click **Playtest** to visit the selected site with the saved definitions.
3. Pick **Abilities** in the asset browser and open an ability. Change its payload, then click **Play draft** in the top bar. Fire it in Expedition. **Reset** starts the same test again. **Back to editor** returns to your draft.
4. Save the pack if you want to keep the edit. The toolbar switches between **World**, **Materials**, **Entities** and **Abilities**. The editor prompts you about unsaved work before leaving. After a save the workspace may reopen to load the new catalogs.
5. Choose **Projects** to return to the project browser. **Export pack** creates a fresh folder under `exports`. Choose an unused name.

The project browser stays open while you work in the editor window. Close a test before starting another. Both previews run silently. **Test in Lab** opens Matter Lab with the selected definitions, including any draft supplied by the editor. Use the material palette and experiments there. Expedition gameplay and world generation run in **Play draft**.

## Files and isolation

- **Current pack** edits the normal app's `asset-pack` folder or the folder selected by `STRATA_ASSETS`. Saving here affects future app launches. Duplicate it first for a separate project.
- Named projects live in `projects/<name>/asset-pack`. To import a pack, copy its `asset-pack` folder there and click **Refresh**. **Open folder** reveals the selected definitions. Studio remembers the selected project and each project's seed and layout in `projects/studio.json`.
- The asset browser links to biomes, materials, creatures, animation, props, abilities and events. For script changes use a text editor. If a definition fails validation, correct the indicated file and refresh.
- Tests use a temporary pack and leave campaign saves and normal app settings alone. Designs you explicitly save in the Lab go to the project's `workshop` folder, or `projects/.current-workshop` for Current pack.
- Duplicate and export include `world.json`, `materials.json`, `creatures.json`, `registry.json`, `prefabs.json`, `expedition.json`, `expedition.rhai` and `behaviors.rhai`. Missing definitions use bundled defaults. Copy custom external files separately. Workshop designs, backups, preferences and campaign saves stay local.

To run the exported pack from PowerShell in the portable Strata folder, use a new terminal session.

```powershell
$env:STRATA_ASSETS = (Resolve-Path '.\exports\Pack 1\asset-pack').Path
.\Expedition.exe
```

This launches a regular game with normal saving. Use Studio's **Playtest** for a disposable run.
