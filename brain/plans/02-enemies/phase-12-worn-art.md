# 12. Worn cells on the sheet

Back to [[plans/02-enemies/overview]]

## Goal
The chosen style is on the sheet, ready for code.

## Changes
- `assets/delve.png`: append cell 30 worn hide cap, 31 worn hide vest, 32 worn bone helm. Existing cells do not move. Each cell is aligned to the worker's cell, so it lies over the worker with no offset.
- `assets/delve-license.txt`: the three new entries.
- Only the art agent writes these two files, following [[codebase/tiny-art]].

## Rules for the cells
- A piece is only ever drawn over the worker, never under. Where it replaces the hat or the clothes it must cover them fully, because it cannot erase them.
- The head piece and the body piece must not both claim a pixel, so the order between them does not matter.
- The hands stay free, because the tool and food are drawn at the hand.

## If the creator picks the recolour
- No cells are appended and this phase is skipped. Phase 13 then recolours the worker's own pixels instead of laying a cell over them. See the alternatives in the overview.

## Verification
- Static: `./dev check`, which runs the palette test on the new cells.
- Runtime: the art agent's picture of the six outfits from the final sheet, both facings, opened by the lead beside the phase 11 picture.
