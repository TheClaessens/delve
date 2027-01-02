# Enemies, combat, loot and worn gear

A spike. All numbers are prototype choices.

## Completed
- See `playtests/enemies.txt` for the whole and the other `enemies` scenarios for the parts. The rules are in [[codebase/simulation-and-rendering]], what the creator decided and what is open in [[codebase/project-direction]], and how to add to it in [[codebase/adding-content]]. The local videos are `captures/enemies/milestone-1.mp4` to `milestone-4.mp4` and `final.mp4`.
- Milestone 5, gear drawn on the worker, was added afterwards and is done. See `playtests/enemies-worn.txt`. The body shows faintly through the armour in the faint frames of the blink, which was judged acceptable, so the layers stayed.
- Changed on the way: a wild world is full from its first step instead of filling up, light hits do not stagger, hunting enemies keep apart, and nothing solid is placed or grows back on an enemy.

## Context
- The world holds only things that stand still. The bronze sword at the end of the first loop hits nothing, and the player has hunger but no health.
- The direction links exploration, survival and automation. Enemies give exploration a risk, survival a second stat, and the sword a purpose.
- Done means: five kinds of enemy appear away from the start and wander, the player can kill them and be hurt by them, they drop their own resources and sometimes gear, and worn armour lowers the damage. Each milestone ends with a video.

## Decisions from the creator
- A player without health wakes at the starting spot with full health and keeps everything.
- Weapons live in the hotbar. Armour does not: it is worn in its own slots, as in Terraria.
- No enemy appears close to the start. Weak kinds come first and stronger ones further out.
- Worn gear on the worker: outfits are put together from one cell per piece when drawn, never drawn whole. The creator saw three looks and liked the fitted and the bold one. The bold one is built, because it reads best at the game's size. The art agent draws the worn pieces.

## Scope
- **Enemies** (`EnemyKind`, names are internal, not copy):

| Kind | Attack | Behaviour | From the start | Drops |
| --- | --- | --- | --- | --- |
| slime | body | hops, slow, hunts when close | 7 tiles | gel |
| boar | body | leaves the player alone until hit, then charges | 10 | raw meat, sometimes hide |
| goblin | spear, long reach | hunts on sight | 13 | mushroom, sometimes hide, rarely a hide cap |
| wolf | body | fast, hunts from far | 16 | raw meat, often hide |
| skeleton | sword | slow, hits hard | 19 | bones, rarely a rusty sword or a bone helm |

- **Items:** bone, raw meat, hide and gel (materials, meat is also poor food), roast (stove: raw meat and wood), bone club (bench: bones and wood), rusty sword (drop only), hide cap and hide vest (bench: hide and gel), bone helm (drop only).
- **Combat:** every swing hurts the enemies in an arc in front of the player. Damage depends on what is held: hands 1, tools 1, bone club 2, rusty sword 3, bronze sword 4. An enemy shows its attack before it lands, so the player can step away.
- **Health:** a meter of five hearts beside hunger. It refills slowly while the player is not hungry.
- **Worn gear:** a head slot and a body slot beside the bar. Milestone 5 also draws the worn pieces on the worker.
- **Out of scope:** bosses, ranged attacks, enemy pathfinding around walls, enemies that damage machines, sprite sheet animation, durability, new sound files (existing sounds at another pitch), day and night, any text or tutorial, save upgrades, a pull request. Work stays on the local branch `enemies` until the creator asks for more.

## Constraints
- The rules stay free of Bevy, in a new `src/enemies.rs` beside `factory.rs`, called from `Game::update`. Drawing goes in `src/enemy_sprites.rs` and follows `loot.rs`: sprites are matched to ids each frame.
- The game stays deterministic and the same at every frame rate. Enemies advance in fixed steps like the factory. Chance comes from `noise` over a saved counter, never from a clock or a crate.
- A zero default must be harmless, because tests and old saves start from `Game::default()`. Health is stored as `hurt`, counted up from zero. Spawning is off by default and `Game::new` turns it on. Test helpers and scenarios stay peaceful unless they ask for the wild.
- Tables first: `ENEMIES` in `catalog.rs` with an `ALL` list and matches without a catch-all arm. Scenarios know every enemy by name.
- No player-facing copy. Icons, numbers and motion only.
- A hit needs motion, a reaction and a sound.
- Only the art agent writes `assets/delve.png` and its licence file. Cells are fixed below so code and art can proceed apart.
- `simulation.rs`, `catalog.rs` and `main.rs` are shared by most phases, so the code phases run one after another.

### Sprite cells appended to `assets/delve.png`
12 slime, 13 boar, 14 goblin, 15 wolf, 16 skeleton, 17 spear, 18 bone, 19 raw meat, 20 hide, 21 gel, 22 roast, 23 bone club, 24 rusty sword, 25 hide cap, 26 hide vest, 27 bone helm, 28 heart, 29 half heart. Milestone 5 adds 30 worn hide cap, 31 worn hide vest, 32 worn bone helm, each aligned to the worker's cell.

### Bevy first
- Used: `Sprite.color` for the flash, per-frame `Transform` as for loot, UI image nodes for hearts and slots, messages through `Happened`.
- Not used: sprite sheet animation, because each character has one frame as the worker does. A physics crate, because circles against `Game::clear` are enough. A random crate, because it would break replays. Bevy timers, because the rules run without Bevy. Picking, for the reasons already in [[codebase/bevy-features]].
- Phase 10 records this in `bevy-features.md`.

### Alternatives
- **Hitting:** (a) click one enemy like a source, which is hard on a small moving sprite and needs a new `Target`. (b) every swing hits an arc in front. (c) lock on to the nearest. Chosen (b): it feels best, needs no pixel aim, and leaves source targeting alone.
- **Wearing:** (a) drag to a slot, which means item dragging must learn places outside the hotbar. (b) a panel behind a key, as the crafting panel. (c) two slots always beside the bar; a click in the world with armour in hand puts it on, as eating works, and a click on a worn piece takes it off. Chosen (c): no new key, panel or Escape rule.
- **Spawning:** (a) all placed by `Game::new`, so the world empties for good. (b) a population per kind, refilled out of sight in its ring. Chosen (b).
- **Enemy bodies:** solid bodies could shut the player in. Chosen: enemies respect machines and sources but pass the player and each other.

- **Gear on the worker:** the worker has one frame and is mirrored by the game, so a worn piece needs one cell, not a sheet of poses. The item icons are too tall to reuse.
  - (a) A layer per place: child sprites of the worker, each a full cell with no offset. Bevy gives position and visibility from the parent. Facing and colour are copied, as for the tool. The body shows faintly through during the blink.
  - (b) One composed picture: the game blends worker and pieces into a 16×16 image when the outfit changes. Facing, colour and the blink then work on one sprite. The game writes the blend and must redo it when a sheet reloads.
  - (c) A sprite material on the worker that samples the pieces, as the trees do for wind. One sprite as in (b), at the cost of a shader with cell maths for a second sheet.
  - (d) A recolour of the worker's own pixels, with no new art. It cannot add a shape, so a helm and a cap differ only in colour.
  - (e) A drawn worker per outfit. Six cells now, and it doubles with every new piece.
  - (f) A second camera that renders the dressed worker to a texture. Most parts, for one small sprite.
  - The creator's main concern is scale: a thousand pieces must not need a drawn character per outfit. That rules out (e). With (a), (b) or (c) the art grows by one cell per piece, and by pieces times frames if the worker is ever animated. Pieces that share a shape and differ in material could later share a cell and swap colours.
  - Chosen (a), for the least code and the closest fit to how the tool and food already hang on the worker. (b) is the fallback if the blink looks wrong on film. (d) stays a candidate for the look until the creator has seen the studies; if picked, it is built as (b) or (c).

## Applicable skills
- `playtest` for scenarios, pictures and videos. `review` before the last video. `brain` for the notes in phase 10.
- Art follows [[codebase/tiny-art]].

## Delegation
- Art: Codex `gpt-6.3-astra`, reasoning medium, in its own worktree, merged before phase 3.
- Code: one implementer per milestone, in order. The lead reads every diff, runs the scenario and films it.
- A fresh reviewer looks at the whole before the final video.

## Phases
Milestone 1, enemies live:
- [[plans/02-enemies/phase-1-art|1. Draw the sheet]]
- [[plans/02-enemies/phase-2-wander|2. Kinds, spawning and wandering]]
- [[plans/02-enemies/phase-3-draw|3. Draw enemies and script them]]

Milestone 2, combat:
- [[plans/02-enemies/phase-4-hit|4. The player hits]]
- [[plans/02-enemies/phase-5-attack|5. Enemies attack]]
- [[plans/02-enemies/phase-6-health|6. Hearts and the felt hit]]

Milestone 3, loot:
- [[plans/02-enemies/phase-7-loot|7. Drops, weapons and food]]

Milestone 4, gear:
- [[plans/02-enemies/phase-8-worn|8. Worn gear in the rules]]
- [[plans/02-enemies/phase-9-slots|9. Slots beside the bar]]

Whole:
- [[plans/02-enemies/phase-10-whole|10. The features together]]

Milestone 5, gear on the worker:
- [[plans/02-enemies/phase-11-studies|11. Studies of worn gear]], then the creator picks
- [[plans/02-enemies/phase-12-worn-art|12. Worn cells on the sheet]]
- [[plans/02-enemies/phase-13-worn-sprites|13. Draw what is worn]]
- [[plans/02-enemies/phase-14-worn-whole|14. Worn gear in play]]

## Verification
- `./dev check` before every commit.
- Each milestone has a scenario in `playtests/`. Run `./dev test <name>`, look at `./dev snap <name>` pictures, then `./dev video <name>` and copy `captures/<name>/video.mp4` to `captures/enemies/milestone-N.mp4`.
- The lead watches each video's overview picture before showing it. See [[codebase/build-and-verify]].
