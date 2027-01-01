# Establish the rock silhouettes

Back to [[plans/01-tiny-art/overview]]

## Goal
Set the visual standard on the pair players must distinguish while mining.

## Changes
- Redraw `assets/delve.png` cells 0 and 1 together. Keep the foot and apparent size consistent with `sources::look`.
- Compare two small studies on grass. Try a low stepped slab and a clustered boulder. Choose the clearer silhouette beside a tree and worker. Cut one broad exposed bronze vein into the ore source. Keep a distinct shape even in grayscale and coordinate with the existing debris.

## Data structures
`SourceKind::Rock` and `BronzeRock` share a stone body and distinct surface shapes.

## Verification
- **Static** — Apply the [[plans/01-tiny-art/overview#Verification|project gate]]. Check the two decoded cells changed and the other ten match the preceding sheet. Confirm the bottom contact point.
- **Runtime** — Inspect `tiny-art` at rest, highlighted and on impact. Check automated mining expectations and watch the break animation for foot sliding.
