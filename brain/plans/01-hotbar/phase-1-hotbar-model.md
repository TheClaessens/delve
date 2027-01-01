# Phase 1: Hotbar model

Back to [[plans/01-hotbar/overview]]

## Goal
The inventory rules exist and are tested without Bevy.

## Changes
- New `src/hotbar.rs`, declared in `src/main.rs`.
- Operations: add an amount of an item, take a whole stack, count an item, equip a slot, step to the next or previous slot with wrap-around, unequip, and read the held item.
- Taking a whole stack empties its slot. The equipped index does not move.
- Stepping with nothing equipped lands on the first slot going forward and the last going back.

## Data structures
- `Item`: Feeder, Mill, Axe, Wood, Planks.
- `Stack`: an item and a count.
- `Hotbar`: seven optional stacks and an optional equipped index.

## Verification
**Static:** the overview commands. Unused-code warnings are acceptable until phase 2.

**Runtime:** unit tests for
- stacking onto an existing slot, and filling the first gap
- taking a stack, including one that is absent
- wrapping both ways, and stepping from nothing equipped
- equipping an empty slot holds nothing
