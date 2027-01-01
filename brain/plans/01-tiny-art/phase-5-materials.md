# Separate raw and processed materials

Back to [[plans/01-tiny-art/overview]]

## Goal
Make the production chain readable at icon size.

## Changes
- Replace `assets/delve.png` cells 2–5. Compare stone with pebble, ore with mineral vein, ingot with ore, and stacked boards with the Town log.
- Give stone a chunky broken edge, ore an irregular warm core, the bar one continuous bevel and boards offset square ends. Use shape to convey processing even without hue.

## Data structures
`Item::Stone`, `BronzeOre`, `BronzeBar` and `Planks` share `hud::tile_of` across views.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Check the four slots and their order. Add one decoded-sheet test in `src/main.rs` beside the existing image tests for dimensions, nonempty cells, binary alpha and membership in the union of both palettes. Include stew. Allow future whole cells appended on the right.
- **Runtime** — Run `./dev test production-line` and inspect its screenshots for planks. Compare the four icons in tiny-art on the dark bar and against grass, checking count overlap.
