# Phase 6: Axe on the ground

Back to [[plans/01-hotbar/overview]]

## Goal
The axe lies near the start and enters the hotbar when the player walks over it.

## Changes
- `src/simulation.rs`: `Game` holds ground items. `Game::new` puts the axe at (2, -2), in the open and two tiles from the player. `Game::update` picks up items within about half a tile, including on frames without movement.
- Machines and belts cannot be placed on a ground item. Both are solid, so covering the axe would make it unreachable and block harvesting for good.
- `src/main.rs`: draw ground items with a small bob so the axe stands out from the scenery. Remove the sprite on pickup.
- The axe goes to the first free slot and is not equipped automatically.

## Data structures
- `Game.drops`: a list of item and position.

## Verification
**Static:** the overview commands.

**Runtime**
- Tests: pickup happens once, fills the first free slot, and placement is refused on the axe's cell.
- By hand: screenshot the start, then walk over the axe and see it move to slot 3.
