# Phase 9: The panel at a station

Back to [[plans/01-first-loop/overview]]

**Goal:** `E` at the bench or anvil opens that station's own list. The gamepad can do all of it.

**Changes**
- `src/main.rs` `play`: E at a crafting station toggles its panel, and at any other machine it operates as before. The nearest machine decides, until phase 10 puts a find under the cursor first.
- `src/crafting.rs`: show the station at the top, so that the list visibly belongs to it. Walking out of reach closes the panel. C while it is open switches to the hand recipes, and E at a station switches back.
- `src/gamepad.rs`: the free North button becomes C. West is E already, and the right stick and South already move the cursor and click.
- Picking the station up closes its panel.

**Data structures:** none new. `Crafting` already holds a `Workplace`.

**Verification**
- Static: `./dev check`. Tests for walking away, switching between the lists, picking the station up, and a pad that opens, crafts and closes.
- Runtime: a scenario with a bench, a furnace and an anvil close together. Craft the furnace at the bench and the sword at the anvil. Snap both panels and compare them with the hand panel.
