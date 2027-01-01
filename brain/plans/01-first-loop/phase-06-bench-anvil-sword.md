# Phase 6: Bench, anvil and sword exist

Back to [[plans/01-first-loop/overview]]

**Goal:** The new things can be given, held and placed, and every recipe is in the tables.

**Changes**
- `assets/delve.png`: widen with 16 px tiles for the bench, anvil, bronze sword and branch, in the palette of the Kenney sheets. No existing sheet has a fitting tile. Existing tiles keep their places. Update the list in `assets/delve-license.txt`.
- `src/catalog.rs`: three items, the new `Work::Crafts`, which accepts nothing, connects to no belt and never works, two machine kinds with it, `HAND_RECIPES` and the recipes of the overview. Add the stove and furnace to the bench.
- `src/hud.rs` `tile_of`, `src/machines.rs` `front`, `src/sound.rs`: the matches the compiler names. Bench and anvil show no panel and make no working sound.

**Data structures**
- `Role::Weapon` for the sword. It does nothing until phase 12.

**Verification**
- Static: `./dev check`. The table test also checks that what a machine processes is a resource.
- Runtime: a scenario that gives and places both stations. E does nothing there yet, and no belt connects. The pickaxe takes both back. Snap them beside the furnace and a tree at several zoom levels, and the three icons in the bar.
