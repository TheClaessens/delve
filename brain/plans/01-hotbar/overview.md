# Hotbar and axe

## Context
The player has no inventory. Wood and planks are bare counters, machines are picked from a separate top-left panel, and trees are harvested by hand with E. A seven-slot hotbar at the bottom of the screen replaces all three. An axe proves the "equip, then use" loop that later tools and gear will reuse.

## Decisions from the creator
- Slots are equipped by click, number row 1-7, numpad 1-7 or scroll wheel.
- The feeder and mill are hotbar items. Equipping one starts placement.
- The axe lies on the ground near the start and is picked up by walking over it.
- Harvested wood and collected planks go into the hotbar.
- Trees can only be harvested with the axe, with a swing animation on left click. E still loads the feeder and collects planks.
- The swing is aimed with the cursor.
- Items can be dragged between slots.

## Scope
- **In:** everything above, held-axe visual, dragging items between slots, removal of the top-left panel and picker.
- **Out:** dropping items into the world, splitting stacks, a larger inventory, stack limits, tool durability, multi-hit trees, sound, saving.

## Behavior
- Slots 1 and 2 start with the feeder and mill, so those keys keep their meaning. Nothing starts equipped.
- New items join their existing stack, otherwise take the first free slot. Five item kinds and unlimited stacks mean seven slots cannot fill up, so there is no "full" case. Revisit this before adding an eighth kind.
- A machine stays in its slot after placement, because equipping it again relocates it. Successful placement unequips it. Otherwise the next stray click would move the machine and delete its belt.
- Escape or right click stows a held machine and cancels a belt drag. It leaves other items equipped.
- World left click has one owner and one order: hotbar, then placing a held machine, then starting a belt on a machine, then swinging a held axe.
- A swing goes toward the cursor and hits the standing tree under it, if that tree is within the existing reach of the player. Otherwise it misses. Aim is fixed at the click, so moving the mouse mid-swing changes nothing.
- A tree's clickable area is its whole visible sprite, trunk and crown. Where sprites overlap, the one drawn in front wins.
- Dragging a slot onto another swaps them, or moves the item if the target is empty. The held item stays held wherever it moves.

## Constraints
- Inventory rules and swing timing stay free of Bevy, like `src/simulation.rs`.
- Icons and numbers only. Any words need the creator's wording.
- No new dependencies or Bevy features. Bevy is pinned to 0.16.1.
- Existing art only. The axe is town tile (7, 10), with its blade facing left. Wood is town (10, 8).

## Alternatives
| Decision | Chosen | Rejected |
|---|---|---|
| Item storage | `Hotbar` owned by `Game`, the only record of wood and planks | Counters mirrored into slots: two sources of truth. One entity per item: moves rules into Bevy |
| Drawing | World sprites that follow the camera, like the current panel | `bevy_ui`: brings click handling, but adds a feature and a second UI style for one bar |
| Swing target | Tree under the cursor, within reach | Nearest tree in the cursor's direction: more forgiving, but can fell a tree the player did not point at |
| Click routing | One pointer system decides in order | Separate swing system: the click that places a machine could also swing |

## Applicable skills
- `review` after implementation, `reflect` at wrap-up. No Bevy or game UI skill is installed.

## Phases
1. [[plans/01-hotbar/phase-1-hotbar-model]]
2. [[plans/01-hotbar/phase-2-resources-as-stacks]]
3. [[plans/01-hotbar/phase-3-hotbar-display]]
4. [[plans/01-hotbar/phase-4-equip-input]]
5. [[plans/01-hotbar/phase-5-machines-as-items]]
6. [[plans/01-hotbar/phase-6-axe-pickup]]
7. [[plans/01-hotbar/phase-7-swing-rules]]
8. [[plans/01-hotbar/phase-8-swing-input]]
9. [[plans/01-hotbar/phase-9-swing-animation]]
10. [[plans/01-hotbar/phase-10-drag-items]]

## Verification
- Every phase: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`.
- Baseline before this plan: 20 tests pass and clippy reports 2 warnings. Add no new ones, apart from the unused code noted in phase 1.
- If `cargo` is not on PATH, use the toolchain paths in `run.command`.
- At the end: [[plans/01-hotbar/testing]].
