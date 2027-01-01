---
name: playtest
description: >-
  Run, test and show the game with the ./dev tools. Use when asked to start the game, prepare
  something for the creator to playtest, or check a change in the real game — "playtest",
  "let me try it", "set up a scenario", "does it work in the game".
---

# Playtest

`./dev help` lists the commands. `playtests/README.md` documents the scenario format.

## Prepare a playtest for the creator

1. Write `playtests/<name>.txt`. Start as close to the interesting moment as possible: machines placed, items in hand, `run` past the boring part.
2. Put what to try and what should happen in the comment at the top. It appears in the terminal at launch.
3. Check that it builds with `./dev check`.
4. Give the creator the exact command: `./dev play <name>`.

Keep a scenario if it will be useful again. Delete one that served a single question.
