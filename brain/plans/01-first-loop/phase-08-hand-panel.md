# Phase 8: The panel for hand recipes

Back to [[plans/01-first-loop/overview]]

**Goal:** `C` opens a panel in which a click crafts an axe.

**Changes**
- New `src/crafting.rs`: one row for each recipe, with the product and then each ingredient with the number it needs. What is lacking is dimmed, and so is a recipe that cannot be made. Hover and press react as in the pause menu. The game runs on, and walking stays possible.
- Dock it at the left side, clear of the player in the middle and of the bar. It has to fit the smallest window.
- A small button beside the bar with its key on it, like the slots have. Without it a new player cannot find crafting.
- `C` toggles. Escape and the cancel button close the panel before they drop a held machine or pause the game.
- `src/placement.rs`, `src/cursor.rs` and the highlight in `src/main.rs`: a click or cursor on the panel does not reach the world. A belt drag that ends on the panel is cancelled.
- `src/dev/`: the click target `recipe:<item>`, `expect crafting open|closed`, and the panel in `live::restart`.

**Bevy**
- Use `ui_widgets::Button` with `Activate`, as `src/pause.rs` does, and `InteractionDisabled` for what cannot be made. Build the rows with `bsn!`, as the bar does.
- Not used: `Popover`, because the panel is docked. `ListBox`, because it models a lasting selection. `Menu` and dialogs, because they depend on focus, which is off. `ScrollArea` waits until a list outgrows the window.

**Data structures**
- A `Crafting` resource with the open `Workplace`, if any. It is view state and is not saved.

**Verification**
- Static: `./dev check`. Tests for Escape order, a click that does not swing the held tool, and rows that follow the contents of the bar.
- Runtime: a scenario that opens, crafts an axe and closes. Snap at 640x480 and at a large window, with enough and with too little. Check it paused, after a restart and in a replayed recording.
