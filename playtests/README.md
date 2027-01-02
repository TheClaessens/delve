# Playtests

Each `.txt` file here describes a situation to start from. `./dev` lists them and starts the one you pick. `./dev play backed-up-mill` starts one directly. Changing a file needs no rebuild.

The comment at the top of a file appears in the terminal when the scenario starts. Say there what the player should try and what should happen.

A scenario begins as a normal new game, with empty hands but without enemies, and its lines run from top to bottom. Positions are tiles, written `x,y` without a space. `0,0` is the center of the map, `x` grows to the right and `y` grows upward. The map ends at 26 tiles from the center. Text after `#` is a comment.

| Line | Effect |
| --- | --- |
| `empty` | Removes everything that stands or lies on the map, and the hotbar contents |
| `clear -4,-1 4,3` | Removes trees, rocks, mushrooms, branches, pebbles and items on the ground between two corners |
| `player -3,-1` | Moves the player. Fractions are allowed |
| `feeder -3,0`, `mill 3,2`, `stove 0,3`, `furnace 3,-1`, `bench 1,0`, `anvil 2,0` | Puts a machine on the map, whether or not the hotbar holds one, and leaves the hotbar as it is |
| `belt mill 0,0 0,2` | Lays a belt from the feeder to this machine through these corners. Of several feeders or machines of a kind, it takes the one placed last. Without corners the belt is straight |
| `give wood 20`, `give axe` | Adds items to the hotbar. The names are in `Item` in `src/catalog.rs`, such as `pickaxe`, `bronze-ore` and `bronze-bar` |
| `hold axe` | Equips an item from the hotbar |
| `wear hide-cap` | Puts on a piece of gear, whether or not the hotbar holds one, and leaves the hotbar as it is |
| `drop axe 2,-2` | Puts an item on the ground |
| `tree 1,-2 1,-3`, `rock 2,0`, `bronze-rock 3,0`, `mushroom 1,-4`, `branch 2,-4`, `pebble 3,-4` | Puts trees, rocks, mushrooms, branches or pebbles here |
| `slime 8,0 9,1`, `boar 11,0`, `goblin 14,0`, `wolf 17,0`, `skeleton 20,0` | Puts enemies here, which wander around that tile and attack a player they see. A boar does so only after it was hit. They never walk closer to `0,-2` than their kind does in a normal game (7, 10, 13, 16 and 19 tiles, `ring` in `src/catalog.rs`), or than where you put them |
| `wild` | Lets enemies appear by themselves, as in a normal game: a full world at the start, unless you put enemies here yourself, and then a new one now and then out of sight |
| `fell 5,2` | Fells trees, breaks rocks and gathers what lies around, which all comes back as usual |
| `hunger 60` | Sets the hunger, from 0 for well fed to 100 for starving |
| `hurt 7` | Sets the damage that the player has taken, from 0 for healthy to just under 10 |
| `load wood 12` | Puts a resource in the feeder that was placed last |
| `run 7.5` | Lets the factory run for some seconds before play starts |

## Sound

`M` mutes and unmutes the game, also without `./dev`. Runs without a window are silent and open no audio device.

## Crafting

`C`, or the button above the left end of the bar, opens and closes the recipes of your hands, also without `./dev`. `E` at a crafting bench or an anvil does the same for the recipes of that station, and walking out of reach closes them. A click on a product crafts it. `Escape` and a right click close the panel before they do anything else. On a gamepad the north button is `C` and the west button is `E`.

## Pause menu

`Escape` pauses when it has no drag, held machine or crafting panel to cancel, also without `./dev`. The panel continues the game, sets the volume and toggles fullscreen, and `F11` does that too. A windowed game keeps these three settings between runs. Runs without a window always start with the defaults.

## Live controls

`./dev` and `./dev play` add these keys to the game. `./run.command` does not have them. They work while the window has focus, and are the same keys on QWERTY and AZERTY.

| Key | Effect |
| --- | --- |
| `P` | Pauses and continues. You can still place things and press `E`. `P` and `N` do nothing while the pause menu is open |
| `N` | While paused, plays one frame of 1/60 s |
| `I`, `O` | Slower and faster: 0.1x, 0.25x, 0.5x, 1x, 2x, 4x, 8x |
| `Backspace` | Starts again and reads the scenario file again. A file with a mistake keeps the current game |
| `B` | Saves a report in `captures/`: a picture and a recording since the last start |
| `G` | Shows the tile grid, the player's centre and reach, and where that centre cannot go |
| `F` | Shows the frame rate, a graph of frame times and the number of entities. Off at the start, and a restart keeps it. The rate holds still while paused |

The window title shows the scenario, the speed, the pause and, with the overlay on, the tile under the cursor.

While such a game runs, saving a sprite sheet in `assets/` shows the new art at once. The ground is the exception: it is built into the game, so it needs a restart.

## Reading a running game

`./dev play <name> remote`, or `./dev play remote` for a fresh game, also starts a [Bevy Remote Protocol](https://docs.rs/bevy_remote) server on port 15702 of this computer. While it runs, `./dev ask` prints the state as JSON: the player's tile, the held item, the hotbar slots, what is worn, the hunger and the damage taken, each machine with its stock, products and belt, each enemy with the damage it has and what it is doing, and whether the game is paused. `./dev ask <method> [params]` sends any other request, such as `./dev ask rpc.discover`. Those can also change the game, which its recording does not show.

## Recordings

Every game started with `./dev` or `./dev play` is recorded to `captures/latest.txt`, which the next start replaces. After a crash, that file shows how it happened. `B` keeps a copy as `captures/report-1.txt`, with a picture next to it.

A recording is a scenario with one `frame` step for each frame, so it works everywhere a scenario does:

- `./dev snap captures/report-1.txt` shows the start and the end.
- `./dev video captures/report-1.txt last 10` films the last ten seconds.
- `./dev trace captures/report-1.txt` prints every change in the hotbar, what is worn, the machines and the number of enemies with its time. `at 20 28.5` at the end also saves pictures of those seconds.
- `./dev test captures/report-1.txt` plays it again and fails if the game panics.

The same build replays a recording exactly. Time stands still in the pause menu, so a video of a recording skips it. After a change to the rules of the game, the same input can lead somewhere else. To keep a bug from coming back, write a short script for it instead of keeping the recording.

## Scripts

Lines below `---` play the scenario. `./dev test` plays every script without a window and checks it, also as part of `cargo test`. `./dev snap <scenario>` plays one script and saves pictures in `captures/<scenario>/`, always including the start and the end. `./dev video <scenario>` films it to `video.mp4` in the same folder, or to a looping `video.gif` with `gif` at the end. Next to it, `video.png` shows evenly spaced moments of the video in reading order. Videos need macOS. When you play by hand, the script is ignored.

Scripts use the same keys, mouse and window as a player, at a fixed 60 frames per second. A run gives the same result every time. When a step fails, the message shows the line and the state of the game.

| Step | Effect |
| --- | --- |
| `walk 3,-1 3,1` | Holds the movement keys until the player arrives at each stop. It does not walk around obstacles |
| `press E`, `press D 1.5` | Taps a key, or holds it for some seconds. Keys: `W A S D E C`, `1` to `9`, `Up Down Left Right`, `Escape`, `F11`, and the zoom keys `-`, `=` and `+`, which type that character |
| `point 5,-2`, `point slot:3`, `point boar` | Moves the cursor to a tile, a hotbar slot or the nearest enemy of a kind, for `click` and `drag` too |
| `click recipe:axe`, `click craft` | Works the crafting panel: the product of a recipe, and the button beside the bar |
| `click head`, `click body` | Works the slots for what is worn, which takes a piece off |
| `click play`, `drag volume:1 volume:0.3` | Works the pause menu: `play`, `mute`, `fullscreen` and a volume from 0 to 1 |
| `click`, `click 5,-2` | Clicks where the cursor is, or points first. `right-click` works only where the cursor is |
| `drag -3,0 0,0 0,2 3,2` | Presses at the first spot and releases at the last |
| `scroll 2` | Scrolls forward through the hotbar. A negative number scrolls back |
| `scroll -1 Control` | The same with `Control` or `Command` held, which zooms. A negative number zooms in |
| `pinch 0.5` | Pinches the trackpad over a few frames. A positive number zooms in |
| `size 800,500` | Resizes the window |
| `wait 2` | Lets time pass |
| `until mill ready 4` | Waits up to two minutes for something to be true |
| `expect wood 3` | Fails unless this is true |
| `expect cursor grab` | Fails unless the mouse cursor is `default`, `grab`, `grabbing`, `crosshair` or `not-allowed` |
| `snap running` | Saves a picture with this name |
| `speed 10` | Speeds up the video from here, until `speed 1`. The game itself does not change |
| `log` | Prints the state of the game |

`until` and `expect` understand:

- `wood 3`, and the same for the other items: the count in the hotbar
- `holding axe`, `holding nothing`
- `worn hide-cap`, `head nothing`, `body nothing`: what the player wears
- about any machine: `mill at 3,2`, `feeder at nowhere`, `mill working`, `stove idle`, `mill ready 2` for its products, and `feeder wood 4` or `stove mushroom 3` for what waits in it
- With two feeders, `feeder at` is true for either one, and `feeder wood` counts both together
- `furnace belt 7` and `furnace cargo 3`: the length of the belt to a machine and what is on it
- `hunger 60`, give or take 1
- `hurt 2`, the damage that the player has taken, give or take 0.5. Health comes back slowly, so check it soon after a hit
- `loot 3`: the number of pieces on the ground
- `enemies 5`, `slime 2`: the number of enemies, all together or of one kind
- `goblin attacking`: one of them shows an attack that has yet to land
- `boar within 1.5`: the nearest one is this many tiles from the player, or closer
- `player 3,-1`
- `zoom 3`: the screen pixels for each pixel of the art. Scripts have no Retina screen, so the levels are 1 to 5, and a game starts at 3
- `tree 5,2 standing`, `rock 2,0 felled`, `mushroom 1,-2 felled`
- `crafting open`, `crafting closed`
- `paused`, `running`, `volume 0.3`, `muted`, `unmuted`, `fullscreen`, `windowed`
