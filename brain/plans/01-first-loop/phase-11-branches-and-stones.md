# Phase 11: Branches and loose stones

Back to [[plans/01-first-loop/overview]]

**Goal:** Bare hands can gather wood and stone.

**Changes**
- `src/catalog.rs`: two sources without a tool. A branch gives 1 wood, a pebble 1 stone.
- `src/sources.rs`: their looks. A branch has its own tile. A pebble needs one too, or the stone picture made smaller, as long as it does not look like a piece of loot.
- `src/simulation.rs` `Game::new`: scatter them after the rocks, so that trees, mushrooms and rocks stay where they are. `scatter` needs a new odd number for each use. 7 already picks the ore, so take 9 and 11.

**Data structures**
- `SourceKind::{Mushroom, Branch, Pebble}` are the kinds without a tool. Scenarios know them by name at once.

**Verification**
- Static: `./dev check`. The table test allows a source without a tool only if one hit breaks it.
- Runtime: a scenario that gathers the wood and stone for an axe with E. Snap a piece of the real map. Something to harvest must be told apart from loot and from rocks that need the pickaxe, at the default zoom.
