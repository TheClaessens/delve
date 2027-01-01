# Phase 9: Held axe and swing animation

Back to [[plans/01-hotbar/overview]]

## Goal
The player sees the axe in hand and a swing that lands when the tree falls.

## Changes
- `src/main.rs`: a held-item sprite attached to the worker, visible while the axe is equipped.
- Rotate it around the bottom of the handle: short wind-up, fast arc, brief settle. Derive the angle from the simulation's swing time so the picture and harvest cannot drift apart.
- Face the cursor's side when a swing starts, and center the arc on the aim direction, including up and down. If the cursor is straight above or below, keep the current facing. Hold that facing until the swing ends, even while walking the other way. The worker and axe mirror together. The source tile's blade points left.
- Draw the axe just above the worker without breaking the depth order against trees.

## Data structures
- A pure function from swing progress, aim direction and facing to rotation and offset.

## Verification
**Static:** the overview commands.

**Runtime**
- Tests: both facings mirror each other, the blade points along the aim at impact, and the pose returns to rest.
- By hand: capture frames of wind-up, impact and rest facing each way, next to trees above, below, left and right of the player. Tune duration and impact point for feel.
