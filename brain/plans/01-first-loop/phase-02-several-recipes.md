# Phase 2: Several recipes per machine

Back to [[plans/01-first-loop/overview]]

**Goal:** A processing machine can have a list of recipes, so that iron is later one row at the furnace.

**Changes**
- `src/factory.rs`: a machine remembers which recipe is running, and its finished goods say what they are. It starts the first recipe in its list for which everything is there.
- `src/simulation.rs`: collecting takes each finished kind that fits in the bar and leaves the rest.
- `src/machines.rs`: the panel shows the product that is ready or being made, and redraws when that changes.
- `src/dev/`: `ready <n>` counts all finished goods.
- `src/catalog.rs`: delete `MachineKind::recipe`, which returns the first of the list, and the test that allows only one. Test that `inputs` names a shared ingredient once.

**Data structures**
- `Machine.working` holds the output of the running recipe, or nothing. `Machine.ready` becomes a `Stock`.
- Choosing a recipe is a pure function of a list and a stock, so a test can pass its own list.

**Verification**
- Static: `./dev check`. Tests for the choice with two recipes, for collecting into a full bar, and for `is_sound` refusing a running recipe that the machine does not have.
- Runtime: `./dev test first-bar` and `first-meal`, and a saved game that continues halfway through a bar.
