# 1. Draw the sheet

Back to [[plans/02-enemies/overview]]

## Goal
Eighteen new 16×16 sprites that sit among the Kenney Tiny neighbours.

## Changes
- `assets/delve.png`: append cells 12 to 29 in the order of the overview. Existing cells do not move.
- `assets/delve-license.txt`: one line per new cell.
- No source files.

## Data structures
- One cell per sprite, one frame per character. Enemies face right, feet on the bottom row, hands empty: the game attaches the spear and the sword.
- Weapons stand upright with the grip at the bottom centre.
- Hearts match the size and weight of the hunger pips from `town.png`.

## Direction
- Follow [[codebase/tiny-art]]: plum edge, four to six colours, only colours that occur in `town.png` or `factory.png`.
- Each enemy needs its own silhouette at game size: slime low and round, boar long and low, wolf long with ears and tail, goblin small and upright, skeleton tall and thin.
- Pairs that must differ: bone and bone club, rusty sword and bronze sword, hide cap and bone helm, raw meat and roast, wolf and boar.

## Verification
- Static: the palette and grid test in `./dev check` passes. The sheet is 480×16.
- Runtime: a contact sheet at integer zoom with every new cell on grass beside the worker, the Town tools and the mushroom. The lead looks at it, and at the cells at 1×, before the merge.
