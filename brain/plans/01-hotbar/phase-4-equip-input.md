# Phase 4: Equip input

Back to [[plans/01-hotbar/overview]]

## Goal
Click, number keys and scroll wheel all equip slots.

## Changes
- `src/hotbar.rs`: one input system that runs after `follow` and before `drag_belt`. It reads Digit1-7, Numpad1-7, left clicks on a slot and the scroll wheel.
- Equip by click on release, when press and release are on the same slot. Phase 10 uses press-and-move for dragging, and a press must not equip a machine and show its ghost.
- Scroll down moves to the next slot. Mouse wheels step once per frame with movement. Trackpads report pixels, so accumulate to a threshold and drop the remainder when the direction reverses.
- Ignore scrolling while the left button is held, so an accidental scroll cannot interrupt a belt drag.
- Ignore all input while the window is unfocused.
- `src/placement.rs`: a press on the bar, including gaps between slots, never reaches the world. A belt drag that started elsewhere may still pass over it.
- Until phase 5, keys 1 and 2 both equip and start the old placement.

## Data structures
- Scroll remainder, local to the input system.
- Bevy's `AccumulatedMouseScroll`, which reports its unit as lines or pixels.

## Verification
**Static:** the overview commands.

**Runtime**
- App tests in the style of the existing placement test: each input source, scroll wrap-around, small pixel scrolls adding up, a press released on another slot not equipping, and a bar click not starting a belt on a machine beneath it.
- By hand: a real mouse wheel and a trackpad. macOS wheel acceleration makes feel impossible to judge from tests. Tune the threshold here.
