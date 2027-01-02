# 8. Worn gear in the rules

Back to [[plans/02-enemies/overview]]

## Goal
Armour can be put on and taken off, and what is worn lowers damage.

## Changes
- `src/simulation.rs`: what is worn, `Game::wear` for the held piece and `Game::take_off` for a place. Wearing swaps with the piece already there, which returns to the hotbar. Taking off is refused when the bar has no room. Damage to the player is lowered by the sum of what is worn, but never to nothing. `is_sound` checks that each place holds a piece that fits it.
- `src/dev/`: setup line `wear <item>`, an `expect`, the remote summary.

## Data structures
- `Worn { head: Option<Item>, body: Option<Item> }` on `Game`, reflected with a default.
- `Event::Wore(Item)` and `Event::TookOff(Item)`.

## Verification
- Static: `./dev check`.
- Tests: wearing moves one piece out of the hotbar, swapping returns the old one, a wrong item is refused, taking off with a full bar changes nothing, the same hit hurts less with each piece and always hurts a little, a fall keeps what is worn, and a save keeps it too.
