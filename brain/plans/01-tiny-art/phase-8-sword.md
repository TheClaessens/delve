# Align the sword with Town tools

Back to [[plans/01-tiny-art/overview]]

## Goal
Read as bronze at rest and keep the blade on its moving trail.

## Changes
- Replace `assets/delve.png` cell 9. Compare with the Town pickaxe and axe. Give the blade a clear stepped point and a compact guard.
- Carry the ingot’s light and shadow into the blade. Keep the dark guard distinct from the grip.

## Data structures
`Item::BronzeSword` stands upright with the grip at bottom center. `swing::blade_point` expects (0, 36) relative to the hand.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Check cell isolation and blade centerline against the existing pivot.
- **Runtime** — Run `./dev test first-loop`. Inspect the crafted icon and consecutive frames of a left and right swing for a floating grip or separated trail.
