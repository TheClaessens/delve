# Phase 7: The craft rule

Back to [[plans/01-first-loop/overview]]

**Goal:** The rules can craft, without any screen.

**Changes**
- `src/simulation.rs`: `recipes_at`, `can_craft` and `craft`. Crafting spends the ingredients and throws the product as loot from the station, or from the player, onto the player's place. It is picked up from there, and stays on the ground if the bar is full, so nothing is lost.
- A station must be in reach. Unknown outputs and missing ingredients change nothing.
- `Event::Crafted` with a sound in `src/sound.rs`. Use an existing sound that fits, and let the creator judge it.

**Data structures**
- `Workplace::{Hands, Machine(id)}`.

**Verification**
- Static: `./dev check`. Tests: exact cost is spent, one missing ingredient changes nothing, out of reach, a full bar, and a recipe of another station is refused.
- Runtime: in a headless test, craft and run on until the product is in the bar.
