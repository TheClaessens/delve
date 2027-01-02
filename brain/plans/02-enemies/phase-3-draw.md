# 3. Draw enemies and script them

Back to [[plans/02-enemies/overview]]

## Goal
Enemies are visible and alive on screen, and a scenario can place them. Ends milestone 1.

## Changes
- `src/enemy_sprites.rs`, new: a sprite per enemy id, created and removed to match the rules, sorted by row with everything else. Motion without extra frames: the slime squashes and hops, four-legged ones bob, all turn to face their way.
- `src/main.rs`: register it.
- `src/dev/`: setup lines `<enemy> x,y` and `wild`, an `expect` for the number of enemies, the remote summary, and the README table. Scenarios are peaceful unless they say `wild`.
- `playtests/enemies-wander.txt`: one of each kind around the player, then a walk outward in a wild world.

## Data structures
- `EnemySprite(id)`, after `LootSprite`.

## Verification
- Static: `./dev check`.
- Runtime: `./dev snap enemies-wander`. Look for each kind readable on grass at the default zoom and the furthest one, correct overlap with trees and the worker, and no sliding without a bob.
- Restart a live playtest and confirm the enemies are drawn once.
- `./dev video enemies-wander` is the milestone 1 video.
