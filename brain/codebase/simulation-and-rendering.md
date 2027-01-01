# Simulation and rendering

- `src/simulation.rs` owns the game state and runs without Bevy. `Game::update` advances the production line in fixed steps and moves the player with collision substeps.
- The rules report what happened in `Game.events`, and `announce` turns it into `Happened` messages. Sound reads those, and other reactions such as animation should too. Equip through `Game::equip` or `Game::scroll`, which report it.
- `src/hotbar.rs` holds the inventory rules without Bevy. `Game.hotbar` is the only record of wood and planks. Seven slots cannot fill up with five item kinds, and `add` panics if that stops being true.
- `src/hud.rs` owns the bar: slot geometry, equip input, item dragging and display. `ItemDrag::blocks_world` keeps a dragged item or its cancel button from acting on the world.
- `placement::pointer` is the only system that turns a left click into a world action. Order: bar, place a held machine, start a belt, swing the axe. Add new tools there, because a second click system would see the same press.
- `placement::swing_aim` and `Game::tree_at` decide both the tree highlight and the swing target. Keep them shared.
- Everything that stands on the ground is depth-sorted by row: trees at `50 - y`, the worker at `50.5 - y`, machines at `49.9 - y`. Keep child offsets well below 1 so they do not cover the next row.
- Wheel units differ by platform. macOS sends trackpads as pixels and mouse notches as speed-scaled lines. Windows touchpads send fractions of a line.
- Solid placements are refused on `Game.drops`, otherwise a machine could make a ground item unreachable.
- `src/placement.rs` converts pointer input to a grid path. A preview may include a temporary endpoint. Committed routes run from feeder to mill regardless of drag direction.
- `Route` includes the machine centers. Its length counts only the intervening tiles. `Route::pose` measures travel from the feeder exit in tile units.
- Do not compare a `Route::pose` heading with `PI`. On macOS `atan2(0, -1)` returns the float just below it. Compare tile positions to find the direction.
- `src/main.rs` projects simulation state into Bevy sprites. Cargo positions, junction visibility and arrow motion come from the line. The horizontal tread is above the tile center because the lower rail occupies part of the sprite.
- Headless tests exercise input, simulation and sprite transforms. A rendered playtest is still needed to judge apparent movement, occlusion and readability. See [[codebase/build-and-verify]].
- `src/pause.rs` holds the pause menu. Pausing stops `Time<Virtual>`, and a system that acts on keys, the cursor or the game also needs `run_if(pause::playing)`. Escape pauses only when nothing else wants it: add a new cancellable action to that check.
- UI is clicked through picking, which has a pointer apart from `ButtonInput`. Runs without a window feed it in `dev::input::apply`, and recordings replay panel clicks that way. `PointerFocusPlugin` stays disabled: a focused button would take Enter and Space in a live game only.
- The game is deterministic: the same start, frame times and input give the same result. Recordings and scripts in `src/dev/` rely on that, so take time from Bevy's `Time` and randomness from `noise`.
- A restart during a playtest (`live::restart`) despawns everything with a `Transform` or an `AudioPlayer` and runs the three spawn systems again. New spawn systems and new resources that hold entities or input must be added there. Avoid `Local` for such state, because a restart cannot reset it.
