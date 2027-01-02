# Machine panel overlap

- [ ] Keep both stock panels legible when machines stand close together. Reproduce in a scratch copy of `playtests/tiny-art.txt` with the stove at `4,0` and furnace at `6,0`. Inspect the counts before and during smelting.
- `placement::panel_position` scores occupied tiles. It has no bounds for neighboring panels. `machines::panels` also skips placement when a panel's own contents are unchanged.
- Check placement after adding or removing a neighbor and when a feeder changes width. Verify at zoom 3 and 5 with snapshots and repeat the same run to check stability.
