# Phase 1: Kinds of work

Back to [[plans/01-first-loop/overview]]

**Goal:** A machine says outright what it does, instead of the code guessing from a missing recipe. Nothing changes in play.

**Changes**
- `src/catalog.rs`: replace `Supply` and `recipe: Option<Recipe>` with `work` and `recipes`. The feeder passes, and the mill, stove and furnace process. `feeds_belts`, `takes_belts`, `inputs` and `accepts` follow from `work`.
- Migrate all readers in `factory.rs`, `simulation.rs`, `machines.rs`, `placement.rs` and `src/dev/`, and delete `Supply`.
- The stove keeps `belt: false`. A belt with several inputs for one machine can still block.

**Data structures**
- `Work { Passes, Processes { belt: bool } }`. `Crafts` follows in phase 6, because clippy refuses a variant that nothing uses. The matches have no catch-all, so the compiler then lists them.

**Verification**
- Static: `./dev check`. Extend the table test: passing machines have no recipes, the others have at least one, outputs are unique within a list, and processing takes time.
- Runtime: `./dev test` gives the same results as before. This phase needs no new pictures.
