# Simulation and rendering

- `src/simulation.rs` owns the game state and runs without Bevy. `Game::update` advances the production line in fixed steps and moves the player with collision substeps.
- The rules report what happened in `Game.events`, and `announce` turns it into `Happened` messages. Sound reads those, and other reactions such as animation should too. Equip through `Game::equip` or `Game::scroll`, which report it.
- `src/hotbar.rs` holds the inventory rules without Bevy. `Game.hotbar` is the only record of wood and planks. Seven slots cannot fill up with five item kinds, and `add` panics if that stops being true.
- `src/hud.rs` owns the bar: layout, equip input, item dragging and display. `ItemDrag::blocks_world` keeps a dragged item or its cancel button from acting on the world.
- The bar is Bevy UI, so it does not depend on the camera's position or scale. Positions come from the laid out nodes through `hud::rect`. Layout runs in `PostUpdate`, so input sees the layout of the frame before.
- The bar reads the cursor itself instead of using Bevy's picking. Picking only finds nodes of a camera that draws to the pointer's window, and the stage draws to an image. The click distance, the cancel rules and a stack that empties during a drag would also need the same state as now.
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
- The game is deterministic: the same start, frame times and input give the same result. Recordings and scripts in `src/dev/` rely on that, so take time from Bevy's `Time` and randomness from `noise`.
- A restart during a playtest (`live::restart`) despawns everything with a `Transform`, a UI `Node` or an `AudioPlayer` and runs the three spawn systems again. New spawn systems and new resources that hold entities or input must be added there. Avoid `Local` for such state, because a restart cannot reset it.
