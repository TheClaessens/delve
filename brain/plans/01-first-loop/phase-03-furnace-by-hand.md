# Phase 3: The furnace by hand

Back to [[plans/01-first-loop/overview]]

**Goal:** E at the furnace loads ore and collects bars, with no belt needed.

**Changes**
- `src/simulation.rs` `interact`: every processing machine can be loaded by hand. `belt` only says whether belts connect as well. This includes the mill.
- With nothing useful in hand, E loads only what makes complete rounds together with the stock. Otherwise the stove would swallow all the wood, which now pays for crafting. Holding an item still loads its whole stack, so filling ahead stays possible. The feeder does not change.
- `src/machines.rs` `slots`: a processing machine shows its input slots while no belt is connected to it.

**Data structures:** none new.

**Verification**
- Static: `./dev check`. Tests for the furnace with and without a belt, for complete rounds at the stove with uneven amounts, and for a held stack that goes in whole.
- Runtime: a scenario that loads 3 ore, walks away, comes back and collects 3 bars. Snap the panel empty, working and ready. Check that `production-line` still collects planks as intended when the player carries wood.
