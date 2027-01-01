# Playtests

Each `.txt` file here describes a situation to start from. `./dev` lists them and starts the one you pick. `./dev play backed-up-mill` starts one directly. Changing a file needs no rebuild.

The comment at the top of a file appears in the terminal when the scenario starts. Say there what the player should try and what should happen.

A scenario begins as a normal new game, and its lines run from top to bottom. Positions are tiles, written `x,y` without a space. `0,0` is the center of the map, `x` grows to the right and `y` grows upward. The map ends at 26 tiles from the center. Text after `#` is a comment.

| Line | Effect |
| --- | --- |
| `empty` | Removes all trees, items and hotbar contents |
| `clear -4,-1 4,3` | Removes trees and items on the ground between two corners |
| `player -3,-1` | Moves the player. Fractions are allowed |
| `feeder -3,0`, `mill 3,2` | Places a machine |
| `belt 0,0 0,2` | Connects the machines through these corners. Without corners the belt is straight |
| `give wood 20`, `give axe` | Adds items to the hotbar: `feeder`, `mill`, `axe`, `wood` or `planks` |
| `hold axe` | Equips an item from the hotbar |
| `drop axe 2,-2` | Puts an item on the ground |
| `tree 1,-2 1,-3` | Plants trees |
| `fell 5,2` | Fells trees, which grow back as usual |
| `load 12` | Puts logs in the feeder |
| `run 7.5` | Lets the factory run for some seconds before play starts |
