# Phase 2: Wood and planks as stacks

Back to [[plans/01-hotbar/overview]]

## Goal
The hotbar is the only record of wood and planks.

## Changes
- `src/simulation.rs`: `Game` owns a `Hotbar`. Delete the `wood` and `planks` fields. Harvesting, loading and collecting use the hotbar. `Game::new` puts the feeder and mill in slots 1 and 2.
- `src/main.rs`: the existing counters read from the hotbar for now.
- Migrate every test that sets or reads the old fields. Keep no accessors with the old names.
- Collecting from an empty mill must not create an empty stack.

## Data structures
- `Game.hotbar: Hotbar`

## Verification
**Static:** the overview commands, and no remaining uses of the old fields.

**Runtime**
- Existing harvest, load and collect tests pass against stacks.
- New tests: collecting nothing leaves no stack, and loading the feeder empties the wood slot.
- Play the full loop with E. The top-left numbers behave as before.
