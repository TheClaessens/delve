# 6. Hearts and the felt hit

Back to [[plans/02-enemies/overview]]

## Goal
The player sees health and feels every hit in both directions. Ends milestone 2.

## Changes
- `src/hud.rs`: five hearts in the strip above the bar, beside the hunger meter, with halves. They jump when one is lost and pulse when one is left, as the hunger pips do. `hud::HEIGHT` does not grow.
- `src/enemy_sprites.rs`: the wind-up shows on the body (a lean back, then a lunge). The goblin's spear and the skeleton's sword are child sprites that thrust or swing with the attack.
- `src/main.rs`: the worker flashes red and blinks while it cannot be hurt. The fall fades the view out and in at the start.
- `src/sound.rs`: the two new events.
- `src/dev/live.rs`: whatever new UI or resources a restart must reset.

## Data structures
- `Hearts` and `Heart(index)` nodes, after `Hunger` and `Pip`.

## Verification
- Static: `./dev check`.
- Runtime: `./dev snap enemies-fight` with pictures at full health, after a hit, at the last heart and after waking. Check the hearts at the smallest window size and beside the crafting button.
- The wind-up must be readable at the furthest zoom: show the video overview to a fresh reader and ask when to step away.
- `./dev video enemies-fight` is the milestone 2 video.
