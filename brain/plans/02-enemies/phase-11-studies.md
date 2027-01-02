# 11. Studies of worn gear

Back to [[plans/02-enemies/overview]]

## Goal
One picture that shows three ways a hide cap, a bone helm and a hide vest can look on the worker, so the creator can pick before anything is built. Nothing in `assets/` or `src/` changes.

## Facts to start from
- The worker is one frame: `assets/factory.png`, column 0, row 10. It faces right and the game mirrors it. Head rows 0 to 9 (hat 2 to 4, brim 5 to 6, face 7 to 9, eyes at columns 6 and 10), body rows 10 to 13 with hands at columns 2 to 3 and 12 to 13, legs rows 14 to 15.
- The item icons in `assets/delve.png` cells 25 to 27 do not fit: each is 13 or 14 rows tall, the torso has four rows. Worn pieces need their own pixels.
- In the game the worker is drawn at 54 px, so one art pixel is 3.375 px. Other things use 3.

## Changes
- The art agent draws study cells, 16×16, aligned to the worker's cell, in three styles:
  - **Fitted:** the piece replaces what the worker already wears and stays inside its outline. The face stays visible.
  - **Bold:** the piece may change the outline by a pixel or two and may cover more, for example a helm over the face, so it reads from further away.
  - **Recolour:** no new shapes. The worker's own hat and clothes take the piece's colours.
- It composes one picture: a row per style, a column for each of the six outfits (none, cap, vest, cap and vest, helm, helm and vest), facing right and mirrored, on the grass colour, at 4× and once at the game's 54 px.
- Output goes to `captures/enemies/`, which git ignores. Study cells are kept there too, for phase 12.

## Verification
- Static: every study pixel is opaque or clear and comes from the Tiny palettes, as `custom_tiles_use_whole_pixels_from_the_tiny_palette` will demand of the final cells.
- Runtime: the lead opens the picture and checks each outfit reads as different from the others at 54 px, that a piece hides what it replaces, and that the mirrored column is a true mirror. Then the creator picks a style, or a mix per piece.
