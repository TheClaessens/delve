# Redraw the small finds

Back to [[plans/01-tiny-art/overview]]

## Goal
Keep hand-gathered finds distinct from mined loot.

## Changes
- Replace `assets/delve.png` cells 10 and 11. Use Town wood colors for a forked branch and a flat cool stone for the pebble.
- Eliminate the two unmatched greens. Keep any leaf subordinate to the fork. Give the pebble a single clear top facet and less mass than the mineable rock.

## Data structures
`SourceKind::Branch` and `Pebble` use foot anchors and E interaction.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Check only these cells changed and every visible branch color now occurs in the references.
- **Runtime** — Run `./dev test bare-hands`. Inspect the E marker over both finds on grass and watch pickup through the first loot frame.
