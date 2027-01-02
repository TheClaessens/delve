# 9. Slots beside the bar

Back to [[plans/02-enemies/overview]]

## Goal
The player sees what is worn and changes it with a click. Ends milestone 4.

## Changes
- `src/hud.rs`: a head slot and a body slot to the right of the bar, always visible. An empty slot shows a dim outline of its kind of piece. A small number shows the total protection. A click on a worn piece takes it off. The slots keep clicks from reaching the world, as the bar does.
- `src/placement.rs`: in `pointer`, a click in the world with armour in hand puts it on, in the same place as eating.
- `src/cursor.rs`, `src/gamepad.rs`: the cursor over a slot, and the pad's use button wears what is held.
- `src/dev/`: a click target for each slot, and the restart list.
- `playtests/enemies-gear.txt`.

## Data structures
- `WornSlot(Place)` nodes. They do not reuse `Slot`, whose index means a place in the hotbar.

## Notes
- Item dragging stays inside the hotbar. Dropping a dragged piece on a worn slot does nothing in this spike.

## Verification
- Static: `./dev check`.
- Runtime: `./dev snap enemies-gear`: take the same skeleton hit bare and armoured and compare the hearts, swap a cap for the helm, take a piece off, try it with a full bar. Check the slots at the smallest window, over the crafting panel, and with the pad.
- `./dev video enemies-gear` is the milestone 4 video.
