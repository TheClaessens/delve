# Phase 8: Swing on left click

Back to [[plans/01-hotbar/overview]]

## Goal
Left click with the axe harvests the tree under the cursor. Bare-handed harvesting is gone.

## Changes
- `src/placement.rs`: the pointer system applies the click order from the overview and ends with the swing, passing the cursor's world position as the aim. Rename `drag_belt` to match its wider role. The current early return when fewer than two machines exist must not block the swing.
- `src/simulation.rs`: delete tree harvesting from `interact` and the tree variant of `Target`. Migrate the tests that harvest with E.
- `src/main.rs`: while the axe is held, highlight the tree under the cursor if it is in reach, so the player sees what a click will hit. Show no tree highlight over the bar. Highlight the E target separately, because both can apply at once.

## Data structures
- `Selector` distinguishes the swing target from the E target.

## Verification
**Static:** the overview commands.

**Runtime**
- App tests: a click on a tree harvests it with no machines placed, a click beside a tree swings and misses, the highlight and the felled tree are always the same, a click on the bar does not swing, the click that places a machine does not swing, and a press on a connected machine starts a belt instead.
- Test that E beside a tree does nothing, with and without the axe.
- By hand: harvest, load the feeder, collect planks, and see both stacks change in the bar.
