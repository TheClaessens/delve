# 2. Kinds, spawning and wandering

Back to [[plans/02-enemies/overview]]

## Goal
Enemies exist in the rules: they appear in their ring, out of the player's sight, and wander near where they appeared.

## Changes
- `src/catalog.rs`: `EnemyKind`, its `ALL` list and the `ENEMIES` table. Add it to the test that compares lists with enums.
- `src/enemies.rs`, new and without Bevy: the enemies, their fixed step, spawning and wandering.
- `src/simulation.rs`: `Game` holds the enemies, `update` advances them, `is_sound` checks them, and test helpers stay peaceful.

## Data structures
- `EnemySpec { name, health, damage, reach, speed, sight, ring, cap, ... }`, one row per kind. Loot comes in phase 7.
- `Enemy { id, kind, at, home, hurt, facing, mind }`, where `mind` is what it is doing and for how long.
- `Enemies { list, next_id, rolled, remainder, wild }`. `rolled` feeds `noise`. `wild: false` means nothing spawns.
- All reflected with `#[reflect(Default)]`.

## Notes
- Movement goes through the same solidity test as the player, in steps small enough for a ten second frame.
- A spawn tile must be free, inside the kind's ring and away from the player.

## Verification
- Static: `./dev check`.
- Tests: the same world after one long frame and after many short ones. Nothing spawns inside the safe ring or in a peaceful game. No kind exceeds its cap. An enemy never leaves the map, never stands in a machine or a tree, and stays near its home. A saved and loaded game continues identically.
- Runtime: comes with phase 3.
