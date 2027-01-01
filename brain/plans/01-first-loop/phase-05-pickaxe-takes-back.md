# Phase 5: The pickaxe takes a machine back

Back to [[plans/01-first-loop/overview]]

**Goal:** Hitting a placed machine with the pickaxe turns it back into an item that flies to the player.

**Changes**
- `src/simulation.rs`: placing spends one from the bar. Delete `unplaced`, `moved_by` and `Factory::relocate`, and the frame around the machine that would move.
- A swing of the pickaxe can target a machine, aimed and in reach as with a rock. Three hits take it loose, so that one stray click does no harm. Use the sounds and the jolt of a rock.
- The machine falls out as loot. So does everything in it: stock, finished goods and the ingredients of a round that was running. Nothing is lost, and a full bar leaves it on the ground.
- One piece of loot for each kind, with a count. A feeder can hold hundreds of logs.
- `src/placement.rs`: with the pickaxe in hand, a click on a machine is a swing. A belt is dragged with anything else in hand, or nothing. The marker shows the machine as the target.
- `src/hud.rs`: a stack of machines shows its plain count.

**Data structures**
- `Swing` targets a source or a machine. `Machine` counts hits as `Source` does. `Loot` gets a count.

**Verification**
- Static: `./dev check`. Tests: pick up and place again, a busy furnace gives back bars, ore and the ore in the fire, the axe does nothing, a full bar, and a connected feeder whose belt goes with it.
- Runtime: rewrite `move-the-mill`: take the mill with the pickaxe, place it elsewhere, connect it again, and still get 24 planks from 12 logs. Adapt the end of `first-bar` and `cursor-shapes`. Snap the hit and the loot.
