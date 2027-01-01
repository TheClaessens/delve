# Connect stew to its ingredient

Back to [[plans/01-tiny-art/overview]]

## Goal
Make food recognizable in hand and distinct from the raw mushroom.

## Changes
- Redraw `assets/stew.png` separately. Use the Town mushroom cap as a small ingredient above a broad rim and a single shaded bowl.
- Keep a clear bowl silhouette. Compare two levels of ingredient detail at hand size and keep the simpler readable one.

## Data structures
`Item::Stew` uses cell (0,0) in a standalone 16×16 sheet.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Verify a visible pixel change, the standalone dimensions and unchanged Delve strip.
- **Runtime** — Run `./dev test first-meal` and inspect `./dev snap first-meal` and tiny-art. Check the held bowl, bar count and eating transition.
