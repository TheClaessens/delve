# Phase 5: Machines as items

Back to [[plans/01-hotbar/overview]]

## Goal
Holding a machine is what puts the game in placement mode. The top-left panel is gone.

## Changes
- `src/placement.rs`: read the held item instead of a private machine slot. Delete `Drag.slot`, the Digit1/2 handling, the picker hit test and the hard-coded top-left exclusion area.
- Successful placement unequips. An invalid cell keeps the machine held. Escape, right click and loss of focus stow a held machine only.
- Equipping a machine during a belt drag cancels the drag. Switching from a machine to anything else removes the ghost.
- Hide the ghost while the pointer is over the bar.
- `src/main.rs`: delete the top-left panel and picker, the `Inventory` marker, and the wood and planks variants of `Count`. Machine stock panels keep using `stock_panel`.

## Data structures
- A mapping from `Item` to machine index, replacing `Drag.slot`.

## Verification
**Static:** the overview commands, and no leftover picker coordinates.

**Runtime**
- Update the placement test to equip from the bar instead of the old icon. It must still prove that relocation removes the old belt.
- New tests: a click after placement does not move the machine, and changing slot clears the ghost.
- By hand: place both machines, connect, relocate one and reconnect. Screenshot the cleared top-left corner.
