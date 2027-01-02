# Set the art direction

Back to [[plans/01-tiny-art/overview]]

## Goal
Give future artists a reference they can use at the pixel grid.

## Changes
- Write `brain/codebase/tiny-art.md`, link it from `brain/codebase/index.md` and replace the incomplete sheet advice in `brain/codebase/adding-content.md`. Include both sheets, the reference pairs below and a reusable generation brief.
- Compare Town pickaxe (7,9), axe (7,10), log (10,8) and mushroom (5,2) with Factory feeder (3,8), mill (3,7) and stove (4,6). Document the 16×16 transparent grid, hard alpha, sampled colors, chunky stepped shapes, dark plum edges often two pixels deep, broad lit top and shadowed front. Keep highlights short. Ban baked halos, gradients, smoothing and background scenery. Allow open legs and negative space where identification depends on them.

## Data structures
Record subject, gameplay distinction, closest sheet and zero-based cell, silhouette, material colors, anchor, surrounding art and smallest display context.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Recheck reference coordinates and colors against decoded PNGs. Confirm both vault links resolve.
- **Runtime** — Run `./dev test stations` and inspect `./dev snap stations` beside the sheet references. Check the brief predicts which details survive normal zoom.
