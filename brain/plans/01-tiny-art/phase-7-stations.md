# Differentiate the crafting stations

Back to [[plans/01-tiny-art/overview]]

## Goal
Preserve recognizable bench and anvil profiles at both scales.

## Changes
- Replace `assets/delve.png` cells 7 and 8. Match the furnace’s perspective and baseline.
- Use a warm thick tabletop with a clear leg gap and a cool projecting horn with a narrow waist. Leave space between supports even where the Factory examples are solid.

## Data structures
`MachineKind::Bench` and `Anvil` share their sprites with inventory and recipe products.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Confirm just the two station cells changed. Check icon bounds against the full machine body.
- **Runtime** — Run `./dev test stations` and `./dev snap stations`. Check normal and close views, station recipes and dark-bar silhouettes.
