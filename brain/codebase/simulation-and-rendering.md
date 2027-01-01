# Simulation and rendering

- `src/simulation.rs` owns the game state and runs without Bevy. `Game::update` advances the production line in fixed steps and moves the player with collision substeps.
- `src/placement.rs` converts pointer input to a grid path. A preview may include a temporary endpoint. Committed routes run from feeder to mill regardless of drag direction.
- `Route` includes the machine centers. Its length counts only the intervening tiles. `Route::pose` measures travel from the feeder exit in tile units.
- `src/main.rs` projects simulation state into Bevy sprites. Cargo positions, junction visibility and arrow motion come from the line. The horizontal tread is above the tile center because the lower rail occupies part of the sprite.
- Headless tests exercise input, simulation and sprite transforms. A rendered playtest is still needed to judge apparent movement, occlusion and readability.
