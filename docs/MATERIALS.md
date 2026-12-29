# Material editor

Open **studio.bat**, select a project and click **Materials**. From a checkout you can also run `cargo run --locked --release --bin main -- --material-editor`. The silent editor loads `asset-pack/materials.json`, or the pack directory set by `STRATA_ASSETS`. If the file is missing, it starts with the bundled definitions.

## Try a reaction

1. The bundled pack opens on **Moon dust** and **Water**. Watch the purple moon ink appear in **Composition**. **Remix** repeats the starting conditions. **Step** advances one 60 Hz tick and pauses.
2. In **Reactions**, click **Turns into** and choose Gold. Watch how much gold forms. Water has its own reverse rule, so some ink still appears. Click **Undo** to recover the original recipe.
3. Select **Moon ink** on the left. Click the B sample above the tank and choose Fire. Open **Heat / life** to see how heating makes Dream mist. Watch the mist decay into Star salt.
4. **Clear** empties the tank. Choose a brush and hold the left button to pour, start a fire, blast or erase. The right button always pours B. Hover over the tank to identify a particle. The bar includes every material. Counts show the four most abundant.

## Create a substance

Click **Liquid**, **Grain** or **Gas** below the list. Accept the suggested ID or type up to 40 letters, digits or underscores. **Copy** duplicates the selected material's fields and outgoing rules. Other substances keep their original targets. A copy gets ordinary phase behavior. Special engine code such as explosive powder ignition stays tied to its built-in ID.

- **Physics** controls mass, drag, gravity or rise, viscosity, grain cohesion, wetness and fuel. Drag a slider and release to apply one edit. Use the minus and plus buttons for small changes.
- **Heat / life** controls heat output and exposure. Select a product and a threshold. Raising heat above zero changes the trigger to cooling. Returning to zero changes it to heating. Liquids and gases can expire into air or another substance. Fire, burning oil, smoke and steam require a timer.
- **Reactions** lists outgoing contact rules in priority order. Add a rule, choose the neighbor and product, then click **Test this contact**. Choose **Any hot material** for the heat mask. Rules run every fourth simulation tick. **Every** spreads checks across particles, with 1 checking each time. **Only tag** filters the source. Poured particles have tag 0. A rule changes the source alone. Select the other sample as A and add its own rule to change both.
- **Looks** edits the display name, Lab hint, color and glow. Use RGB sliders or click the hex value. Reset glow restores the default lighting behavior. Some built-in effects and creature tissue colors depend on particle tags.

## Save and recover

The chamber runs an isolated simulation. Each accepted change restarts the sample with the draft definitions. **Undo** and **Redo** retain up to 64 edits. **Save pack** writes the validated file, backing up an existing version as `materials.json.bak`. The editor refuses to overwrite an external edit. Close and reopen to load that change.

Restart Lab and Expedition to use the saved pack. IDs and phases are fixed because saved worlds reference them. Once a new ID is saved, undo stops before removing it. The format allows 36 extra materials beyond the 27 built-ins and up to 512 contact rules. Saving does not change existing worlds, scenes, creatures or settings.
