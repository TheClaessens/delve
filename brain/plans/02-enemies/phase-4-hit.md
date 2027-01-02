# 4. The player hits

Back to [[plans/02-enemies/overview]]

## Goal
A swing hurts every enemy in front of the player, and a dead enemy is gone.

## Changes
- `src/catalog.rs`: damage per held item, with `Role::Weapon` carrying its number. Bare hands and tools do 1.
- `src/simulation.rs` and `src/enemies.rs`: at the moment of impact, enemies within reach and inside the arc around the aim take damage and are pushed back. Reach is tested at impact, not at the click. Bare hands may swing when an enemy is in the arc. Events for a hit and a death.
- `src/swing.rs`: the weapon sticks on a hit as a tool does, and chips fly off the enemy.
- `src/enemy_sprites.rs`: a white flash and a short shrink on death.
- `src/sound.rs`: the two new events, using existing files at another pitch.
- `src/main.rs`, `src/cursor.rs`: the crosshair when a swing would hit an enemy.

## Data structures
- `Event::Hurt(EnemyKind, Point)` and `Event::Slain(EnemyKind, Point)`.
- A hit enemy is stunned for a moment, which is also its knockback.

## Notes
- Source and machine targeting stay as they are. A swing that has a source target still hits enemies in the arc.
- The test `a_sword_swings_but_leaves_a_tree_alone` keeps passing.

## Verification
- Static: `./dev check`.
- Tests: each weapon kills each kind in the expected number of swings. An enemy behind the player or out of reach is untouched. An enemy that walks out of reach before impact is missed. One swing hits two enemies that stand together. Every hit is reported once.
- Runtime: scenario `enemies-fight.txt` starts here, with the sword against a slime and a boar. Check the flash, the push and the sound.
