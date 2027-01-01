# Phase 12: The sword swings

Back to [[plans/01-first-loop/overview]]

**Goal:** The bronze sword feels like a weapon, although it hits nothing yet.

**Changes**
- `src/simulation.rs` `swing_at` and `src/main.rs`: whatever can be swung is a tool or a weapon. Ask that in one place on `Item`.
- `src/swing.rs`: the length of the blade belongs to the item instead of to the axe, so the trail follows the sword's tip. Keep the same motion at first.
- No source names the sword as its tool, so trees and rocks ignore it. Do not add a target, damage or an enemy.

**Data structures**
- The blade point for each item that swings, beside the other drawing numbers.

**Verification**
- Static: `./dev check`. Tests: a swing at a tree leaves it whole, and there is no highlight.
- Runtime: a throwaway scenario with snaps one to three frames apart, in all directions, as the `playtest` skill describes. Compare the trail with the axe and check that the axe did not change.
