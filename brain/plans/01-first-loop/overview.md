# First gameplay loop

## Context

The systems exist separately: harvesting, machines, the hotbar. A new game hands the player everything, so there is nothing to work towards. This plan joins them into one chain that starts with empty hands and ends with a bronze sword, and builds the crafting that later content will lean on.

| Step | Where | Proposed cost |
| --- | --- | --- |
| Branches, loose stones | E, aimed with the cursor | 1 wood or 1 stone each |
| Axe | Hands | 2 wood, 2 stone |
| Pickaxe | Hands | 2 wood, 3 stone |
| Crafting bench | Hands | 8 wood |
| Furnace | Bench | 4 wood, 10 stone |
| Stove | Bench | 4 wood, 6 stone |
| Bronze bar | Furnace, 3 s | 1 bronze ore |
| Anvil | Bench | 5 bronze bars |
| Bronze sword | Anvil | 3 bronze bars, 2 wood |

The sword needs 8 bars in total, so 8 ore: three bronze rocks. Costs are prototype numbers in one table.

## Scope

Included:
- Harvesting by hand, picking machines up again, an empty start, a recipe list for each station and for the hands, the crafting panel, hand-loading the furnace, the bench, the anvil and the sword.

Excluded:
- Feeder, belts and mill in a new game. They stay in the code and in the scenarios. The mill goes too because nothing uses planks.
- Upgrading stations, iron, furnace fuel, enemies and damage, recipes that must be discovered.

## Decisions by the creator

- `C` opens the hand recipes anywhere. `E` at a bench or anvil opens that station's own list.
- What stands in the world and what the player produced are different things. Mushrooms, branches and loose stones belong to the world: the player harvests them with `E`, with the targeting of the tools. Only loot flies to the player.
- The pickaxe takes a placed machine back.
- Crafting is instant, and the product pops out. Only processing machines take time.
- The sword swings but hits nothing yet.
- The stove is made at the bench from wood and stone.

## Constraints

- The rules stay free of Bevy systems. The panel only calls them.
- No words on screen: icons, numbers and key labels only.
- A machine without a recipe counts as a feeder today (`MachineKind::feeds_belts`). Phase 1 removes that before any station exists.
- Placed machines stay counted in the bar today, and placing one more moves the closest. Phase 5 replaces that: placing takes the machine out of the bar, and the pickaxe is the only way to move one. Both ways side by side would be two rules for one thing.
- Belts, panels, flames and sounds know a machine by its place in a list that never shrinks. Phase 4 changes that before anything can be removed.
- Old saves may break. They are moved aside already.

### Where recipes live

1. **A list on each station, and one for the hands (chosen).** Each list is visibly its own, and adding a recipe is one row.
2. One global table with a station column. Allows a recipe in two places, which is the opposite of what the creator wants.
3. An upgraded station as a new kind that extends the old one. Copies drawing and placement for each tier.

Upgrades later: give `Recipe` and `Machine` a `level`, and let `Game::recipes_at` return every recipe up to the machine's level. An upgraded station then keeps its earlier recipes by itself. Picking it up must then keep the level as well, which a stack in the bar cannot hold yet. Do not add the field now. Keep `recipes_at` the only way to reach a list, so that the filter has one home.

## Shared names

- `Work::{Passes, Processes { belt }, Crafts}` on `MachineSpec`, next to `recipes: &'static [Recipe]`. Replaces `Supply` and the optional recipe.
- `HAND_RECIPES`, `Workplace::{Hands, Machine(id)}`, `Game::recipes_at`, `Game::can_craft`, `Game::craft`, `Event::Crafted`.
- `Machine.id`, given out by the factory like the ids of loot, and `Factory::remove`.
- A recipe is identified by its output within its list. Code, saves and scenarios all use that.
- `SourceKind::{Mushroom, Branch, Pebble}`, sources without a tool. `Patch` goes away. New items: `Bench`, `Anvil`, `BronzeSword`.

## Applicable skills

- `playtest` in every phase, `brain` in phase 13, `review` before the pull request.

## Phases

1. [[plans/01-first-loop/phase-01-kinds-of-work]] (done)
2. [[plans/01-first-loop/phase-02-several-recipes]] (done)
3. [[plans/01-first-loop/phase-03-furnace-by-hand]] (done)
4. [[plans/01-first-loop/phase-04-removable-machines]] (done)
5. [[plans/01-first-loop/phase-05-pickaxe-takes-back]] (done)
6. [[plans/01-first-loop/phase-06-bench-anvil-sword]] (done)
7. [[plans/01-first-loop/phase-07-craft-rule]] (done)
8. [[plans/01-first-loop/phase-08-hand-panel]] (done)
9. [[plans/01-first-loop/phase-09-station-panel]] (done)
10. [[plans/01-first-loop/phase-10-harvest-by-hand]] (done)
11. [[plans/01-first-loop/phase-11-branches-and-stones]] (done)
12. [[plans/01-first-loop/phase-12-sword-swing]] (done)
13. [[plans/01-first-loop/phase-13-empty-start]] (done)

Phases 1 to 9 build on each other. Phase 10 needs 9, because both change what E does. Phase 11 needs 10, phase 12 only 6, and phase 13 all of them.

## Verification

- `./dev check` passes after every phase.
- `./dev test first-loop` plays from empty hands to the sword without any `give`.
- `./dev play first-loop` for the creator to judge pace and feel.
