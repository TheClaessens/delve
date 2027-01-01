# Phase 3: Hotbar display

Back to [[plans/01-hotbar/overview]]

## Goal
The bar is visible at the bottom center and always matches the hotbar.

## Changes
- `src/hotbar.rs` or a sibling display module: spawn seven slots with a number, an icon and a stack count. A system updates contents when the hotbar changes.
- Reuse the current look: 60 px slots, 68 px spacing, existing panel colors. The equipped slot gets the pale selector color and a slight size increase.
- Show counts only for wood and planks.
- `src/main.rs`: position the bar in `follow`. Extend the camera's southern limit by the bar height, because at the map's bottom edge the player would otherwise stand behind the bar.
- Keep slot geometry in one function that phase 4 also uses for clicks.

## Data structures
- `Slot(usize)` component to link sprites to hotbar slots.
- Slot geometry: window size and index to a screen rectangle.

## Verification
**Static:** the overview commands.

**Runtime**
- Test that icon, count and highlight follow changes to the hotbar.
- Screenshot at 1152x720 and at a small resized window: centered, sharp, readable counts.
- Walk to all four map edges. The player stays visible above the bar.
