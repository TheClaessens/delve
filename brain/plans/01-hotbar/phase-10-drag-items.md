# Phase 10: Drag items between slots

Back to [[plans/01-hotbar/overview]]

## Goal
The player can arrange the bar by dragging.

## Changes
- `src/hotbar.rs`: an operation that swaps two slots, either of which may be empty. The equipped index follows its slot's contents, so reordering never changes what is held. A running swing or machine placement continues.
- Pressing an occupied slot and moving past a few pixels starts a drag. Releasing on another slot swaps. Releasing on the same slot, between slots or outside the bar cancels. A drag never equips.
- The item stays in its slot until release, so pickups and harvests cannot take its place. Cancel if the stack empties during the drag, for example by loading the feeder with E.
- Escape, right click and loss of focus cancel the drag. While an item is dragged, Escape and right click do not also stow a held machine.
- A drag that began on the bar never places, swings or starts a belt.
- Display: the icon follows the cursor above everything else, its source slot dims and the target slot lights up. Hide any placement ghost and tree highlight during the drag.

## Data structures
- Drag state shared by the input and display systems: source slot, press position and whether the threshold was passed.

## Verification
**Static:** the overview commands.

**Runtime**
- Unit tests: swapping two stacks, moving to an empty slot, and the held item unchanged when either slot is equipped.
- App tests: a small wobble still counts as a click, release outside the bar changes nothing, each cancel path, and no world action from the drag.
- By hand: reorder all items, then use number keys in the new order. Screenshot a drag in progress.
