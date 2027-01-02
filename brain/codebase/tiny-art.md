# Tiny art

## Choose a neighbor first
- Open `assets/town.png` and `assets/factory.png` at integer zoom. Count columns and rows from zero. Keep the chosen neighbor visible while drawing.
- For tools, compare Town pickaxe (7,9) and axe (7,10). Grip at bottom center, blade upright. Check both swing directions against the trail.
- For finds, food and materials, compare Town mushroom (5,2) and log (10,8). Give a find a recognizable profile against grass. Anchor the foot. A rock stands, a pebble lies flat, a piece of stone fits in a hand.
- For machines, compare Factory stove (4,6), mill (3,7) and feeder (3,8). Fill most of the square. Round off top corners in single steps. Show the top, then the darker front. Keep the bench leg gap and anvil waist open. Leave moving parts such as the furnace flame to the game.

## Draw on the grid
- Use one transparent 16×16 cell. Each pixel is fully opaque or clear. No smoothing, cast shadow, glow, gradient or backdrop.
- Wrap the silhouette in dark plum `#3F2631`, often two pixels deep. Thin the edge where it would swallow a small detail. Look at the gaps between objects as well as their outlines.
- Start with a flat mass, add a connected shadow below and a short highlight above. Aim for four to six colors. Reserve single bright pixels for something meaningful, like spots on a mushroom cap.
- Sample the matching sheet. Useful light to dark ramps are steel `#C0CBDC #8B9BB4 #5A6988`, wood `#EAA56C #BD6C4A #763B36`, bronze `#FFD896 #FDBE53 #E38628` and leaf `#84C669 #479F4A`.
- Test pairs by shape. Ore is jagged and the bar has a long bevel. Planks have square ends and a log has a round cut. A small version should keep the same distinction.

## Worn gear
- One cell per piece, next to its icon cell. The icon is drawn larger than the piece is on the body, so it cannot be reused.
- Draw it over Factory worker (0,10), on the same grid, so that it fits with no offset. It faces as the worker does, and the game mirrors it.
- It lies over the worker and cannot erase anything. Cover the hat or the clothes it replaces in full, outline included.
- A head piece and a body piece never claim the same pixel, so any two go together.
- Leave the hands free for the tool and food.
- Check every combination with `./dev snap enemies-worn`.

## Brief for a new sprite
> Draw [subject] beside [sheet and cell] for [world, hand or UI]. It must read differently from [closest lookalike] because [action]. Use [distinctive silhouette], [sampled ramp] and [anchor]. Work front-on in 16×16 hard pixels with heavy plum edges, a lit top and a darker face. Keep [overlay area] clear. Transparent background. Check at [smallest display size] against [neighbors].

## Study before the sheet
- When the look is open, draw each variant as loose cells in `captures/`, which git ignores, and put them in one picture: a row per variant, on the grass colour, enlarged and at the size the game draws. The creator picks from that picture, and only then does the sheet change.
- Draw a variant of something layered as the layers themselves, not as a finished whole. The picture then also proves that the parts combine.
- A cell is named by column, then row: `tile(sheet, x, y, h, size)`. The worker is column 0, row 10 of `assets/factory.png`.

## Who draws
- The creator has chosen a Codex `gpt-6.3-astra` agent at medium reasoning to draw new sprites, in its own worktree, from this note. The lead reviews the pictures.
- Only the art agent writes `assets/delve.png` and its licence file. Fix the cell numbers first, so that code and art can proceed apart.

## Ship
- In staged scenes, separate nearby processing machines vertically, or their stock counters overlap. See [[plans/machine-panel-overlap]].
- Treat enlarged generations as studies. Resolve each pixel on the final grid. Append new cells to the right of `assets/delve.png`, preserving existing slots. Stew lives in `assets/stew.png`. Update the matching license inventory.
- Compare at 1× and integer zoom, then use `./dev snap tiny-art` and `./dev video tiny-art`. Check grass, dark bar, counters, held poses and recipes where applicable. Add a shot for new art. See [[codebase/adding-content]].
