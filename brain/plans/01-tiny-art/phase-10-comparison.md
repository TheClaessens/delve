# Deliver the synchronized comparison

Back to [[plans/01-tiny-art/overview]]

## Goal
Show all 13 changes in real play at the same time and scale.

## Changes
- Repeat the baseline commands into `captures/tiny-art-review/after/`. Use a scratch Swift/AVFoundation composition on macOS to produce `captures/tiny-art-review/before-after.mp4`. Keep captures outside tracked assets.
- Preserve native pixel scale without stretching, smoothing or cropping. Include held close views of the harder pairs. If timing differs, recapture with identical inputs. Keep original takes intact.

## Data structures
Two silent 60 fps movies with equal frame counts, matching scenario hash and shot times. Place Before left and After right with labels outside the game.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Run the final project checks. Compare decoded opaque pixels and masks against the original for all 13 cells. Verify Kenney hashes, asset paths, order and license accuracy. Check the final movie’s dimensions, duration and frame count.
- **Runtime** — Play the exported MP4 through. Check start, impact, flame, sword and last frames against source snapshots. Confirm all 13 comparisons are visible, with matching camera and UI. Deliver the playable file and shot timestamps alongside the guide.
