# Bevy features

Delve uses Bevy 0.20 with its `2d`, `ui` and `audio` profiles. This is the review of what the engine offers, so the same questions are not researched again. The source of every engine crate and example is in `~/.cargo/registry/src/*/`.

## In use

| Feature | Use |
| --- | --- |
| Tilemap chunks | The ground as one entity instead of one sprite per tile |
| Audio | Sounds for chopping, picking up, placing and the running mill |
| Camera projection, pinch gestures | Zoom |
| Gamepads | Playing without a mouse and keyboard |
| Animation, easing curves | Sources that shake, break or are pulled up, and grow back |
| Sprite materials | Wind in the trees |
| 2D materials | The trail of a swung tool |
| System cursors | A cursor that shows what a click will do |
| States, widgets, settings | Pausing, with volume and fullscreen kept between sessions |
| Button widget, `InteractionDisabled`, BSN scenes | The crafting panel and its button beside the bar |
| Reflection | Saving the game |
| `Sprite.color` above 1 | The white flash of a hit enemy and the glow before its attack |
| Sprite children and anchors | The weapon in an enemy's hand, turned around its grip |
| Sprite children | Worn gear: one child of the worker for each place on the body, in `src/worn.rs`. Position and visibility come from the parent, facing and colour are copied |
| UI image nodes | Hearts, the slots for worn gear, and the dark view after a fall |
| Asset hot reloading | Editing a sprite sheet while the game runs. The ground is built in and needs a restart. Development only |
| FPS overlay, remote protocol | Frame times and live inspection. Development only |

## Does not fit

- **Fixed timestep.** The production line already advances in fixed steps and walking in substeps, and recordings depend on the current frame times.
- **`Time<Fixed>` and `Timer` for enemies.** The rules run without Bevy. They count their own steps and seconds, which are saved and replayed.
- **`AnimationPlayer` for enemies.** Their motion follows from what they do and how far along that is, which a clip would have to be kept in step with.
- **A physics crate.** Bevy has no collisions of its own. Distances and `Game::clear` are enough, for enemies too.
- **A random number crate.** `noise` over a saved counter gives the same game in a replay and after loading.
- **An image composed per outfit, for worn gear.** The game would blend the pieces itself, and again whenever a sheet reloads. Its one gain is the blink after a hit: with layers, the worker's own clothes show faintly through the gear in the faint frames. Each lasts four frames and the outfit stays readable. Use this if it starts to bother.
- **A sprite material for worn gear.** One sprite too, at the cost of a shader that finds cells in a second sheet.
- **A second camera that renders the dressed worker to a texture.** Too many parts for one small sprite.
- **Picking for enemies.** A swing hits all in an arc, so nobody has to click a small sprite that moves.
- **Picking for the hotbar.** See [[codebase/simulation-and-rendering]].
- **Picking for the world.** `placement::swing_aim` has rules that picking cannot express, such as a tree in front of a machine.
- **Bevy's screenshot and video recording.** `src/dev/film.rs` films without a window and gives the same frames every time.
- **Particles and trails.** Bevy 0.20 has neither. Splinters and leaves are small sprites whose path follows from their age, and the trail is a shader on a square, both in `src/swing.rs`.
- **`mesh2d` arcs for the trail.** Their edges are smooth, and the art is made of whole pixels.
- **3D, PBR, glTF, Solari, atmosphere, meshlets, DLSS.** The game is flat pixel art.
- **Web and mobile support.** The target is PC and Mac.
- **A widget for the hunger meter.** `bevy_ui_widgets` has sliders and buttons, which take input, and no meter. The meter is a row of plain image nodes.
- **`Button` for the slots of worn gear.** They stand beside the bar and take clicks as it does, from the cursor, so that one check keeps both from acting on the world.
- **Feathers.** Its look is made for editors.
- **`Popover`, `ListBox`, `Menu` and dialogs for the crafting panel.** It is docked and holds no selection, and menus and dialogs depend on focus, which is off.
- **`ScrollArea`.** No list of recipes outgrows the smallest window yet. Add it when one does.
- **Accessibility labels, fonts and text input.** They need copy or type choices from the creator.

## Worked around

- **Buttons answer every mouse button.** `Activate` does not say which one. The right button cancels here, so the crafting buttons ignore an `Activate` on the frame the right button is released. The pause menu does not.

- **`Text2d` layout.** Bevy 0.20 drops a text change while no text is in view, so `install` in `src/main.rs` turns culling off for all of them. After an upgrade, remove that line and see whether `counters_that_change_out_of_view_are_drawn_anew` still passes.

## Waits for a design decision

- **Bloom, vignette, fullscreen materials, 2D lighting.** Useful once there is a day and night or an underground.
- **Embedded assets.** Useful once there is a build to hand out.
- **Skeletal and sprite sheet animation.** The current sheets have one frame per character.
