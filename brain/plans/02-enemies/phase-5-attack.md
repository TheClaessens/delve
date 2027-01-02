# 5. Enemies attack

Back to [[plans/02-enemies/overview]]

## Goal
Enemies hunt and hurt the player, and a player without health wakes at the start.

## Changes
- `src/enemies.rs`: hunting when the player is in sight, giving up beyond the leash, and an attack in three parts: a visible wind-up, the strike, a rest. The strike lands only if the player is still within the kind's reach. The boar hunts only after it was hit.
- `src/simulation.rs`: `hurt` on `Game`, a short time without damage after each hit, a push away from the attacker, slow healing while hunger is low, and the fall: back to the start with `hurt` at zero and everything kept. Enemies never enter the safe ring. `is_sound` checks the new fields.
- `src/dev/`: setup line `hurt n` and an `expect` for it.

## Data structures
- `Game.hurt: f32`, counting up to `MAX_HURT` 10.
- `Mind::{Idle, Roam, Hunt, WindUp, Strike, Rest, Stunned}` with its time.
- `Event::Wounded(Point)` and `Event::Fell(Point)`.

## Notes
- The wind-up is long enough to step out of reach: that is the whole of dodging.
- Pausing stops this by itself, because it all runs inside `Game::update`.

## Verification
- Static: `./dev check`.
- Tests: a player who stands still is hit at the kind's rate and no faster. A player who steps back during the wind-up is missed. The spear reaches further than the slime. A boar ignores the player until hit. Health never goes below zero or above full. The fall moves the player to the start and keeps the hotbar. Healing stops when hungry. No enemy crosses into the safe ring.
- Runtime: extend `enemies-fight.txt` with a skeleton and a goblin that attack, and a fall.
