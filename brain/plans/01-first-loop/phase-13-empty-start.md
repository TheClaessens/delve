# Phase 13: An empty start, and the whole loop

Back to [[plans/01-first-loop/overview]]

**Goal:** A new game starts with nothing and can be played to the sword.

**Changes**
- `src/simulation.rs` `Game::new`: no items in the bar and none on the ground. Put a few branches and pebbles at fixed places near the player, enough for the first tool without searching.
- Tests: about twenty unit tests in `simulation.rs`, `save.rs`, `hud.rs`, `placement.rs`, `gamepad.rs` and `dev/script.rs` count on the old items and their slots. Move that kit into `test_game` and the test apps.
- Playtests: rewrite `first-session` as `first-loop`, from nothing to the sword. Give `first-meal` its tools and stove. Add `give feeder 2` and `give mill` at the top of those that count on slot numbers: `first-bar`, `hunger`, `cursor-shapes`, `pause` and `zoom`.
- Brain: update `project-direction`, `adding-content` (recipe, station, source without a tool), `simulation-and-rendering` and `bevy-features` through the `brain` skill. Then delete this plan.

**Data structures:** none new.

**Verification**
- Static: `./dev check`. Add a test that starts from the sources without a tool and adds whatever sources, recipes and stations then become possible, until nothing is new. It must reach every item except the feeder, mill and planks. This catches later content that nobody can obtain.
- Runtime: `./dev test first-loop` without any `give`. Time it and count the walking. Check that three bronze rocks are in reasonable reach of the start and that hunger does not end the first loop.
- Hand it to the creator with `./dev play first-loop`. Ask about the costs, the look of the panel and the craft sound.
