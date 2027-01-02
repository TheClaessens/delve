# 7. Drops, weapons and food

Back to [[plans/02-enemies/overview]]

## Goal
Killing pays: each kind drops its own resources, sometimes gear, and the bench and stove make use of them. Ends milestone 3.

## Changes
- `src/catalog.rs`: the ten items with their rows, and the armour role for the three worn pieces, which stay plain items in the hotbar until phase 8. Loot rows on `EnemySpec`. Recipes: bone club and the two hide pieces at the bench, roast at the stove. The reach test also walks enemy loot, so nothing is listed as out of reach by accident.
- `src/hud.rs` (`tile_of`) and `src/swing.rs` (`blade_point`): the new items.
- `src/enemies.rs` and `src/simulation.rs`: a slain enemy throws its loot, rolled from the saved counter. Loot stays on the ground when the bar is full.
- `playtests/enemies-loot.txt`.

## Data structures
- `Drop { item, chance, min, max }`, a list per kind.
- `Role::Gear(Place, f32)` with `Place::{Head, Body}` and the protection it gives.

## Notes
- With ten more kinds the bar can fill for the first time. Check that nothing is lost and that it reads clearly.
- Raw meat feeds less than a mushroom and roast more than stew.

## Verification
- Static: `./dev check`.
- Tests: over many kills each drop comes close to its chance, and the same kills give the same loot after a load. Every new item comes out of the reach walk. A full bar leaves loot on the ground.
- Runtime: `./dev snap enemies-loot`: kill one of each, pick up, craft the club at the bench, roast meat, swing the club and the rusty sword. Look at each item in the bar, in the hand and on the ground.
- `./dev video enemies-loot` is the milestone 3 video.
