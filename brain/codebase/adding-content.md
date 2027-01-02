# Adding content

`src/catalog.rs` has one table each for items, sources and machines. Rules, drawing, scenarios and remote inspection follow from them.

- **Resource or product:** a variant of `Item`, its entry in `ALL`, its row, and its picture in `hud::tile_of`.
- **Something to harvest:** a variant of `SourceKind` with its tool, or none to harvest it with E in one go, its hits, loot and size, its look in `sources::look`, its animations and its sound. `Game::new` decides where it stands: scattered by `noise`, and for what the first tools need also at the fixed `FIRST_FINDS`. A source without a tool is where every chain starts.
- **Machine:** a variant of `MachineKind` with its work and recipes, an `Item` to carry it, and what sits on its body in `machines::front`. With `Work::Processes { belt: true }` belts connect to it, without further code. A station with `Work::Crafts` only holds recipes for the player to craft: nothing goes into it. The hotbar counts only the machines that are carried: placing spends one, and the pickaxe gives it back with all that it held, which `Machine::contents` lists.
- **Recipe:** one row in the list of its machine, or in `HAND_RECIPES`. Crafted recipes take no time.
- **Enemy:** a variant of `EnemyKind`, its entry in `ALL` and its row: the name for scenarios, how it fights, how far from the start it lives (`ring`), how many there are (`cap`) and what it drops, each drop with a chance and a count. Keep `ALL` in the order of the rings, which the compiler checks. Then its cell and gait in `enemy_sprites::look`, what it holds in `weapon` and its colors in `splinters`. All face right in the sheet. The world holds `cap` of each kind, only while `Enemies.wild` is on. Changing a drop changes what the scripted kills give, so run the `enemies` scenarios.
- **Within reach:** a test in `catalog.rs` starts with what sources without a tool drop and follows the tools, recipes and stations from there. What enemies drop counts from the start, because bare hands hurt them. A new item has to come out of that walk, or be listed in the test as out of reach on purpose.
- **Gear:** an `Item` with `Role::Gear`, its place on the body and how much less a hit takes. A new place on the body also needs a field in `Worn` and a slot in `hud.rs`, which widens the smallest window. Gear is not a resource, so it goes on no belt and into no feeder or recipe.
- **Tool or weapon:** an `Item` with `Role::Tool` or `Role::Weapon`, and its blade point in `swing::blade_point`. Anything that names a tool as its tool can be hit with it, and a weapon fells nothing. A swing of either also hurts every enemy in front of the player, by `Item::damage`. Damage of at least `enemies::STAGGER` of an enemy's full health also pushes it back and breaks off its attack, so a number here decides which enemies the weapon holds off. `swing.rs` gives all of them the same motion, and draws them upright with the grip at the bottom centre of their tile.

The matches have no catch-all arm, so the compiler lists what a new variant still needs. Keep it that way. A test compares the `ALL` lists with the enums.

Scenarios know every kind by its name at once. `playtests/first-loop.txt` plays the whole chain from empty hands to the sword, and `playtests/enemies.txt` goes on from the sword to worn armour.

For custom sprites, follow [[codebase/tiny-art]] before drawing or generating. It covers both custom sheets, Kenney references and checks in play.
