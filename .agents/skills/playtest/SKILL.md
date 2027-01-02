---
name: playtest
description: >-
  Run, test and show the game with the ./dev tools. Use when asked to start the game, prepare
  something for the creator to playtest, or check a change in the real game — "playtest",
  "let me try it", "set up a scenario", "does it work in the game".
---

# Playtest

`./dev help` lists the commands. `playtests/README.md` documents the scenario format.

## Check a change in the real game

1. Add or extend a scenario with a script that goes through the change, including `expect` steps for the rules and `snap` steps for the looks.
2. Run `./dev test <name>` while working. It needs no window or screen access and takes about a second.
3. Run `./dev snap <name>` and look at the pictures it lists. Tests cannot judge overlap, alignment or readability.
4. For movement and timing, run `./dev video <name>` and look at `video.png`, the overview of the video. Use `snap` steps for details, since the overview is small.
   For an effect that is over in half a second, neither shows enough. Write a throwaway scenario in your scratch folder with `size 776,480` and `snap` steps one to three frames of 1/60 s apart, for each direction it can go, and run `./dev snap <path>`. Put the pictures in one sheet to compare them.
5. Show the creator the picture or video that matters. For a pull request, `./dev video <name> gif` makes a file that GitHub plays in place.

A script replaces the temporary input and screenshot systems that earlier work added to the game code.

## Compare a visual change

1. Before editing, run the same scenario through `test`, `snap` and `video`. For sprite changes start with `tiny-art`. Check the first frame and hold each subject in view long enough to recognize it.
2. Save the script and its captures in a separate baseline folder under `captures/`. Reruns reuse the output names. Keep the same frame size, zoom sequence and timing for both takes.
3. Check matched snapshots and frame counts before joining the movies. If identical runs differ, locate the changed pixels. Overlapping machine counters can obscure each other even when the simulation agrees. If you restage the scene, record both takes again.
4. Inspect the exported comparison at action frames and at the end. For small sprites, include an integer-scale close-up so details survive playback at reduced size.

## Look into something the creator saw

1. If they just played or the game crashed, copy `captures/latest.txt` to your scratch folder before anything else, because their next start replaces it. Only otherwise ask for a report name. `B` saves reports as `captures/report-<n>.txt`, with a picture. Recordings of another build may play differently.
2. Run `./dev trace <recording>` for what the rules did and when. Find the moment in the description, then add `at <seconds>` and look at what the screen showed then. If the two disagree, the fault is in the drawing and not in the rules. For movement, use `./dev video <recording> last 10`.
3. Once you understand the problem, reproduce it with a short scenario that fails. Then fix the game and keep the scenario.

## Look into a game while the creator plays

Give the creator `./dev play <name> remote`. It behaves like `./dev play` and also answers on port 15702, on this computer only. Run `./dev ask` to print the state as JSON: player, held item, hotbar, machines, line counters and pause. It is a snapshot of that moment, so ask again after the creator has done something. `./dev ask <method> [params]` reaches the rest of the Bevy Remote Protocol, for example `./dev ask rpc.discover`. Only read: a change made this way is not in the recording.

## Prepare a playtest for the creator

1. Write `playtests/<name>.txt`. Start as close to the interesting moment as possible: machines placed, items in hand, `run` past the boring part.
2. Put what to try and what should happen in the comment at the top. It appears in the terminal at launch.
3. Check that it builds with `./dev test <name>`.
4. Make sure the creator's own folder has the version to try. Work from other branches or worktrees is not in it, and an older version can look the same. Switch it only when it has no uncommitted work, build it, and name something visible that shows it is the right version.
5. Give the creator the exact command: `./dev play <name>`, and mention the live keys: `P` pause, `N` one frame, `I`/`O` slower or faster, `Backspace` restart, `G` collisions, `F` frame rate and entity count, `B` save a report.

Keep a scenario if it will be useful again. Delete one that served a single question.
