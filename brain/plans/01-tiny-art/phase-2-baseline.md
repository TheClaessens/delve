# Preserve the original footage

Back to [[plans/01-tiny-art/overview]]

## Goal
Make every replacement easy to locate in a matching pair of takes.

## Changes
- Add `playtests/tiny-art.txt`. Save original PNGs, revision, scenario hash, snapshots and movie under a fresh ignored `captures/tiny-art-review/before/` before touching art. Copy outputs out of the reused scenario folder immediately.
- Start at zoom 3 on branch, pebble and both rocks beside Town foliage. Gather and mine. Move to a furnace, bench and anvil beside a working Kenney machine. Show stone, ore, bar, planks and stew in the bar or as drops. Hold stew, open recipes, then swing the sword at zoom 5. Stage supplies directly. Use one even frame size throughout.

## Data structures
One deterministic script with short holds, named snapshots, state expectations and a shot list mapping each cell to a time.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Check the shot list covers 13 cells and record the precise initial layout. Keep the same scenario and build settings for both takes.
- **Runtime** — Run all three tiny-art commands from the overview twice. Inspect the first frames and named shots. The stage waits explicitly for Town and Factory only. If custom art loads late, resolve readiness in `src/dev/stage.rs` and repeat both baseline runs before editing art.
