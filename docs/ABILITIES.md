# Ability editor

Open **studio.bat**, select a project and click **Abilities**. From source you can also use `cargo run --locked --release --bin expedition -- --ability-editor`. The editor uses the current asset pack, including custom materials and creatures.

## Try the range

The bundled pack opens on **Glacier bolt**. Click the pool to scatter frost salt on the water. Aim higher to compensate for gravity. Right-click and drag to fly. **Repeat** keeps firing at the last point. **Cast** fires there once when ready. Hover over the range to identify the material. **Step** advances one simulation tick and pauses.

Change **Pool** to oil and the projectile's **Material** to fire. Try zero blast size to isolate the material reaction. Add a creature on the wooden platform and try a direct hit. **Reset** restores the room. Changing the biome selects the backdrop and the region reported to events. The room itself stays the same.

Under **World events**, select **Second wind** and click **Hit player**. An incoming shot deals damage and the event grants temporary protection. Click again after the guard expires. The timer shows how long it takes for the event to become available again. Click inside the range to blast while an event is selected. Select **Harvest**, add a creature and blast it to try the kill trigger.

## Build a power

1. Choose **Abilities** or **World events** and click **New**. **Copy** duplicates a visual entry. Click the name to rename it and **Edit hint** to describe it. IDs are assigned automatically and remain stable for saved games.
2. Choose a trigger and cooldown. Abilities fire on cast. Events can repeat at an interval, respond to a blast, kill or damage taken, or run on entering a biome. Cooldown is measured in ticks, with 60 ticks per second. An event that occurs during cooldown is skipped.
3. Select an effect on the left. Use the arrows next to **Effect** to change its type. Click the material swatch or name to pick a payload. Drag sliders or use the minus and plus buttons. **Add effect** appends another action. **Earlier**, **Later** and **Remove** edit the sequence. Up to four actions run in order.
4. Test changes in the range. It runs the selected entry in a temporary room with its own player, physics, creatures and cooldowns. Accepted edits reset the room. Existing Expedition saves and settings stay untouched.
5. Click **Save pack**. Restart Expedition, open **Powers** and page through the list. Equip an ability or toggle events independently.

| Effect | Behavior |
| --- | --- |
| Projectile | An aimed shot with speed, gravity, direct damage and a fuse. Hitting terrain, a solid body, a creature, liquid or grains releases its material and optional blast. Gas allows passage. Expiry also releases the payload. |
| Jet | Spray particles toward the pointer. |
| Strike | Blast the first obstacle along the aim line or the target point. |
| Boost | Set the player's velocity. Positive X goes right and positive Y goes down. |
| Emit | Release particles at an offset from the player with a chosen velocity. |
| Heal | Restore health, up to 100. |
| Guard | Block damage for the specified duration. |

Events can emit, heal and guard. The range tests one entry at a time. Expedition supports multiple active events. Projectile speeds are in pixels per second and gravity is in pixels per second squared. Up to 64 player projectiles can fly at once. They survive checkpoints and ordinary scrolling. Travel to a new destination or leaving the active simulation window clears them.

## Scripts and files

Amber entries use functions from `expedition.rhai`. **Use visual preset** starts an editable replacement. Presets only approximate conditional scripts. Custom functions start from a general template. **Restore Rhai function** returns the entry to the original script. The editor leaves all script source intact.

Teal entries keep their actions in the optional `visual` field in `asset-pack/expedition.json`. The `script` field remains the stable ID. Existing packs without visual entries continue to load. Use `STRATA_ASSETS` to select another pack. Each list supports 24 entries. Undo and redo keep up to 64 revisions. Saving protects newly published IDs from removal by undo.

Save checks for external edits and keeps the previous file as `expedition.json.bak` before replacing it. In a source checkout with no local file, the first save creates it from the bundled pack. Run `expedition.bat --check-scripts` to validate the pack. See [SCRIPTING.md](SCRIPTING.md) for custom functions.
