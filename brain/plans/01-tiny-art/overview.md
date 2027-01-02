# Tiny art for Delve

## Completed
- See [[codebase/tiny-art]] and `playtests/tiny-art.txt`. The two matching 1,031-frame takes were joined with FFmpeg and a six-second enlarged comparison. The local export is `captures/tiny-art-review/before-after.mp4`.
- The palette and grid check runs in `./dev check`. In staged scenes, separate nearby processing machines vertically so their stock counters do not overlap.

## Context
- The Tiny Town axe, pickaxe, log and mushroom use dark plum `#3F2631` for 54–71% of visible pixels. Delve’s rock uses 25% and stone 31%. Compare outline weight by eye. These measurements are clues, never quotas.
- Factory’s feeder, mill and stove fill 248–254 of 256 pixels. Their broad planes help them read beside the worker. Delve’s branch also introduces two greens absent from either sheet, `#86C66A` and `#489E4A`.
- Success means a new sprite can sit among its Tiny neighbors without calling attention to its origin, while a player can still tell what to pick up, mine, craft or eat.

## Scope
- Publish reusable art guidance first. Redraw every custom bitmap in place, all 12 cells of `assets/delve.png` (192×16) and the separate `assets/stew.png` (16×16). Deliver one synchronized gameplay MP4 showing every change.
- Preserve Kenney sheets, sounds, procedural effects, UI layout, gameplay, save data, zoom, license notices and sprite addresses. No new in-game copy or items.

## Constraints and choices
- Recoloring alone leaves thin contours. Whole-sheet generation risks moving cells and pivots. Choose individual, reference-led redraws packed into the existing row. Compare alternatives on the rock pair before proceeding. Serialize writes to the shared strip.
- Bevy 0.20.1 supplies nearest sampling. Existing sprite rectangles already address this grid. An atlas migration adds no visual benefit. Use the existing headless film path for reproducible timing on macOS. Leave PC and Mac game dependencies unchanged.
- Prefer synchronized side-by-side footage over successive takes so differences stay visible in motion. Archive both takes separately because capture names repeat.

## Applicable skills
- Use `brain` for the durable guide, `imagegen` for transparent sprite redraws with actual sheet references and `playtest` for scenarios, snapshots and film. Inspect each result at native size before packing.

## Phases
- [[plans/01-tiny-art/phase-1-direction|1. Set the art direction]]
- [[plans/01-tiny-art/phase-2-baseline|2. Preserve the original footage]]
- [[plans/01-tiny-art/phase-3-rocks|3. Establish the rock silhouettes]]
- [[plans/01-tiny-art/phase-4-finds|4. Redraw the small finds]]
- [[plans/01-tiny-art/phase-5-materials|5. Separate raw and processed materials]]
- [[plans/01-tiny-art/phase-6-furnace|6. Fit the furnace to its live flame]]
- [[plans/01-tiny-art/phase-7-stations|7. Differentiate the crafting stations]]
- [[plans/01-tiny-art/phase-8-sword|8. Align the sword with Town tools]]
- [[plans/01-tiny-art/phase-9-stew|9. Connect stew to its ingredient]]
- [[plans/01-tiny-art/phase-10-comparison|10. Deliver the synchronized comparison]]

## Verification
- Each phase uses the static gate below and its local checks. Run `./dev check` for formatting, compilation, linting and tests. Review conventions and keep new tests passing. Fix failures before handoff.
- From phase 2 run `./dev test tiny-art` and `./dev snap tiny-art` after every sprite batch. Inspect actual PNGs at gameplay size and integer enlargement. Recheck relevant scenarios and watch movement with `./dev video tiny-art`.
- For both takes run those three commands in order. Review `video.png` and the movie. Run `./dev test` and `./dev check` on the combined result. See [[codebase/build-and-verify]].
