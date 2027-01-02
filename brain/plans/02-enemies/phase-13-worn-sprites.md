# 13. Draw what is worn

Back to [[plans/02-enemies/overview]]

## Goal
The worker in the world shows the head piece and the body piece from `Game.worn`, in every pose the worker has.

## Changes
- `src/hud.rs` or `src/catalog.rs`, beside the icon table: the worn cell of each piece of gear, matched without a catch-all arm, so a new piece does not compile without one.
- `src/main.rs`: two children of the worker, one per `Place`, spawned with it. Each shows the worn cell at the worker's size with no offset, or is hidden when the place is empty. They change only when the worn piece changes, as `wield` does for the tool.
- `draw` in `src/main.rs`: the layers copy the worker's facing and colour each frame, as the tool and the held food do. Position, the walk bob and the lunge come from the parent.
- `src/dev/live.rs`: the restart list, if a new spawn system is added.

## Data structures
- `WornLayer(Place)` on each child. It must not carry `Worker`, because other code expects one worker sprite.

## Notes
- Depth: the layers sit just above the worker and below the swing trail, between 0 and 0.03, each at its own depth.
- `draw` must still run when the layers are missing, because a test spawns the worker alone.
- While the worker blinks after a hit, each layer blends on its own, so the body shows faintly through the armour. Phase 14 judges this on film. The fix, if it is needed, is one composed picture instead of layers.

## Verification
- Static: `./dev check`. New tests: a layer shows the worn cell of what `Game.worn` holds and hides when empty, it follows a swap from cap to helm, and it mirrors and flashes with the worker (model: `food_in_the_hand_flashes_and_blinks_with_the_worker`).
- Runtime: `./dev snap enemies-gear` at zoom 5. Look at the worker bare, dressed and swapped, facing both ways and in the middle of a swing.
