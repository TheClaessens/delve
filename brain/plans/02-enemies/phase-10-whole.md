# 10. The features together

Back to [[plans/02-enemies/overview]]

## Goal
The spike holds up against every other feature, and its lessons are kept.

## Changes
- `playtests/enemies.txt`: one run from a sword in hand to armour on, in a wild world.
- `playtests/tiny-art.txt`: a picture for the new art.
- Fixes for whatever the checks below find.
- Brain: [[codebase/adding-content]] gains the enemy and the worn piece, [[codebase/simulation-and-rendering]] the new module and its rules, [[codebase/project-direction]] the prototype choices and open questions, [[codebase/bevy-features]] what was used and rejected.

## Checks between features
- Paused: nothing moves, attacks or heals.
- A live restart: enemies, hearts and slots appear once.
- Every zoom level, and the smallest window.
- Gamepad: swing, wear, take off.
- Save and load in a game with a window, with `HOME` set to a temporary folder: enemies, health and worn gear return, and a save with an older number in its header is moved aside without a crash, so that the new game is wild.
- A recording replays to the same end.
- The first loop from empty hands in a wild world still reaches the sword. Enemies must not make the start harder.
- A machine placed where an enemy stands, a belt through a herd, loot under an enemy, a source that regrows under one.

## Verification
- Static: `./dev check`, and `./dev test` on its own for the full list.
- A fresh reviewer with the `review` skill gets the whole diff and looks only for faults between the parts, reproducing each.
- `./dev video enemies` is the final video.
