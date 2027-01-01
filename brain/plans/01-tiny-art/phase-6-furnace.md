# Fit the furnace to its live flame

Back to [[plans/01-tiny-art/overview]]

## Goal
Make the furnace belong beside the stove while keeping their purposes clear.

## Changes
- Replace `assets/delve.png` cell 6. Use Factory massing, rounded upper corners and a substantial dark frame. Simplify the masonry to a few large planes.
- Keep the lower mouth clear and dark. Give the top a distinctive flue. Let the existing effect convey active heat.

## Data structures
`MachineKind::Furnace` uses the same item tile for the body and icon. The live flame is centered at local (0, −24).

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Verify the cell delta, palette and opening against `machines::front`.
- **Runtime** — Run `./dev test hand-smelting` and inspect idle and burning frames beside the stove. Check flame clearance, placement preview and progress display.
