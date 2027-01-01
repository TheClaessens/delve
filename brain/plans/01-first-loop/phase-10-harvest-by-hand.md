# Phase 10: Harvest by hand

Back to [[plans/01-first-loop/overview]]

**Goal:** A mushroom is part of the world and is harvested with E. What comes out is loot and flies to the player.

**Changes**
- `src/catalog.rs`: a source may need no tool. The mushroom becomes such a source: one hit, one mushroom as loot, no gap, so the player can walk over it.
- `src/simulation.rs`: delete `Patch` and its picking, drawing, saving and scenario code. Regrowth, blocked tiles and loot are those of sources. Walking over a mushroom no longer picks it.
- Targeting is that of the tools: the source in front under the cursor, within reach, whatever is in the hand. `interact` gets the aim. A find under the cursor comes first, then the nearest machine as before, including a station.
- `src/main.rs` `highlight`: the same marker as for a tool. The machine's marker hides while E would harvest, so the screen shows what E will do. The cursor shape stays as it is, because it tells what a click does.
- `src/sources.rs`: the look and a short pull out of the ground. It has growing back already. `src/forage.rs` keeps only the food in the hand.
- A cursor on the bar or the panel harvests nothing.

**Data structures**
- `SourceSpec.tool` becomes `Option<Item>`. No new kind of object in `Game`.

**Verification**
- Static: `./dev check`. Tests: walking over it picks nothing, E needs the cursor on it and reach, a tool swing leaves it alone, a find beside a machine comes first only under the cursor, and a full bar leaves the loot on the ground.
- Runtime: adapt `first-meal` and `hunger`. Snap the marker on a mushroom beside a machine. Harvest one with the gamepad, where the right stick aims as it does for the axe.
