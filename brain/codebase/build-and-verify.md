# Build and verify

- `cargo` may be missing from an agent shell's PATH. `./run.command` finds it and passes its arguments on: `./run.command test --locked`, `./run.command clippy --all-targets --locked`, `./run.command fmt --check`. Without arguments it starts the game.
- Start the game for a few seconds after changing systems or queries. Conflicting Bevy queries compile, and tests that register only some systems can miss them, but the full schedule panics at launch.
- When running the built binary directly, set `BEVY_ASSET_ROOT` to the repository root so assets load.
- To check visuals when the OS blocks window capture, add a temporary scripted system that injects input and saves frames with Bevy's `Screenshot::primary_window()`. Remove it afterwards.
- To prove a regression test catches a bug, put the old code back, run the test and restore the fix. If you restore with `mv` or `cp -p`, `touch` the file afterwards. The old modification time can make Cargo treat the broken build as fresh.
