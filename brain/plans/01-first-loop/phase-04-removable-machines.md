# Phase 4: Machines that can go away

Back to [[plans/01-first-loop/overview]]

**Goal:** The factory can lose a machine without confusing what refers to the others. Nothing changes in play.

**Changes**
- `src/factory.rs`: each machine gets an id that never returns. Belts hold ids. `Factory::remove` cuts the belt, puts its cargo back as cutting does now, and hands over the machine with all it holds.
- `src/machines.rs`, `src/placement.rs`, `src/sound.rs`: panels, flames, counters, progress bars and hums hold ids. One whose machine is gone despawns, as loot sprites do in `src/loot.rs`.
- Placed machines are redrawn when the set of machines or belts changed, and no longer only after a click. A machine can now vanish during `Game::update`.
- `src/save.rs`: ids are unique and below the next one.

**Data structures**
- `Machine.id` and the next id in `Factory`, like `Loot.id` and `Game.looted`.

**Verification**
- Static: `./dev check`. Tests: with two lines, remove the first feeder and the second line keeps running. Remove a machine in the same frame in which its panel, flame and hum are drawn.
- Runtime: `./dev test` gives the same results as before.
