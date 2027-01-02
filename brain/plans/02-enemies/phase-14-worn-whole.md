# 14. Worn gear in play

Back to [[plans/02-enemies/overview]]

## Goal
Proof on film that worn gear looks right while playing, and notes that match. Ends milestone 5.

## Changes
- `playtests/enemies-worn.txt`: close up at zoom 5, the worker goes through the six outfits, walks both ways, swings a sword, eats, takes a hit from a skeleton and blinks, and walks behind a tree.
- `playtests/tiny-art.txt`: a shot of the worn pieces.
- Fix what the film shows. The likely one is the body showing through the armour during the blink.
- Brain: in [[codebase/project-direction]] remove armour from the open questions, in [[codebase/adding-content]] add the worn cell to the steps for a new piece of gear, in [[codebase/bevy-features]] record the way that was used and the ways that were not, in [[codebase/tiny-art]] the rules for a worn cell. Mark the milestone done in the overview.

## Verification
- Static: `./dev check`.
- Runtime: `./dev test enemies-worn`, the snaps of each outfit, then `./dev video enemies-worn`, copied to `captures/enemies/milestone-5.mp4`. The lead opens the overview picture and the close snaps before showing the film.
- A fresh reviewer reads the diff of phases 13 and 14 and must reproduce each fault it reports.
