# Phase 7: Swing rules

Back to [[plans/01-hotbar/overview]]

## Goal
The simulation can run a timed swing that harvests the aimed tree at the moment of impact.

## Changes
- `src/simulation.rs`: start a swing toward an aim point, only when the axe is held and no swing is active. `Game::update` advances it.
- Start at about 0.3 seconds per swing with impact halfway. Tune in phase 9.
- On impact, harvest the standing tree under the aim point if the player is within reach of it: one wood and the existing regrow time. Otherwise the swing finishes and nothing happens.
- Check reach at impact, because the player can move during the swing.
- Changing the held item cancels the swing. Impact happens exactly once, even if one slow frame covers the whole swing.
- E still harvests until phase 8, so the game stays playable.

## Data structures
- `Game.swing`: optional elapsed time and aim point, in world tile units.
- A query for the reachable tree at a point, covering the full sprite and preferring the front tree. Phase 8 reuses it for the highlight. It is separate from the machine query.

## Verification
**Static:** the overview commands. Unused-code warnings for the swing are acceptable until phase 8.

**Runtime:** unit tests for
- no wood before impact, and exactly one after
- a single oversized time step
- a second click during a swing
- swinging without the axe, and switching away mid-swing
- aiming at the farther of two reachable trees fells that one only
- aiming at empty ground, a tree out of reach or a harvested tree gives nothing
- aiming at the crown counts, and overlapping sprites pick the front tree
