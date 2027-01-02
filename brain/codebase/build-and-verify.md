# Build and verify

- There is no CI. The creator declined it, so do not add it unless asked. Run `./dev check` before every pull request. It prints only failures and takes about 40 seconds. Commit with `./dev check && git commit`, without a pipe in between.
- Base separate pull requests on `main`. Put work that depends on other open work in one combined pull request: a stacked one merges into the branch below it, so its work can miss `main`.
- Commit, push with a pull request, and merge are three steps, and each waits for the creator to ask. The usual order: commit on a branch, the creator plays it, then the pull request, then the merge.
- Merge with a merge commit, keep the merged branch unless asked to delete it, and check out `main` again afterwards.
- Never verified, so say so when a change depends on it: a gamepad on real hardware (only simulated input so far), and any Windows build (there is no CI).
- `cargo` may be missing from an agent shell's PATH. `./run.command` finds it and passes its arguments on: `./run.command test --locked`, `./run.command clippy --all-targets --locked`, `./run.command fmt --check`. Without arguments it starts the game, which continues from the player's save. `new` starts over and keeps the old save under another name.
- Engine features for development sit behind this crate's `dev` cargo feature, which `./dev` passes and `./run.command` does not. Tests that need one run only with `--features dev`, as in `./dev check`. The `dev` module itself is gated on `debug_assertions`, so plain `cargo test` still plays the scripts. Cargo caches both builds side by side, so switching between the two costs nothing.
- A second worktree is ready at once after `cp -cR <main checkout>/target ./target`, which copies nothing on APFS and saves building the engine. Two agents can then work in parallel on parts that touch different rules.
- Conflicting Bevy queries compile, and tests that register only some systems can miss them, but the full schedule panics at launch. The scripted playtests in `cargo test` run the full schedule.
- When running the built binary directly, set `BEVY_ASSET_ROOT` to the repository root so assets load.
- `./dev test` plays the scripts in `playtests/` through the complete game without a window. `./dev snap <name>` also saves pictures. Use these instead of temporary screenshot systems. The `playtest` skill explains when, `playtests/README.md` explains the format.
- `src/dev/stage.rs` runs the game without a window. It disables winit, pipelined rendering and audio, so no run opens an audio device, compiles pipelines synchronously and sets the time of each frame by hand. A frame with zero time redraws without changing the game, which is how a picture is read back. Engine warnings appear only in runs that make pictures.
- The save, the settings file, the audio device and real gamepads exist only in a game with a window. To check those without touching the player's files, start the built binary with `HOME` set to a temporary folder. Losing focus already writes a save.
- A test that compares pictures needs a scene that stands still. Trees sway, so clear them or keep the time at zero.
- A warning that `bevy_ui_render/ui.wesl` has an unresolved import comes from the engine while its shaders load. The UI draws correctly afterwards.
- To prove a regression test catches a bug, put the old code back, run the test and restore the fix. If you restore with `mv` or `cp -p`, `touch` the file afterwards. The old modification time can make Cargo treat the broken build as fresh.
