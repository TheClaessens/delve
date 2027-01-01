// Player input as plain data, so scripts can play the game without a keyboard or mouse.
use super::*;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::window::WindowResized;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Key(KeyCode, bool),
    Button(MouseButton, bool),
    // Logical pixels from the top left, or nothing when the cursor is outside the window.
    Cursor(Option<Vec2>),
    Wheel(MouseScrollUnit, f32),
    Size(Vec2),
}

// What happens in the coming frame.
#[derive(Resource, Default)]
pub struct Pending(pub Vec<Input>);

pub fn key(name: &str) -> Result<KeyCode, String> {
    use KeyCode::*;
    Ok(match name {
        "W" => KeyW,
        "A" => KeyA,
        "S" => KeyS,
        "D" => KeyD,
        "E" => KeyE,
        "1" => Digit1,
        "2" => Digit2,
        "3" => Digit3,
        "4" => Digit4,
        "5" => Digit5,
        "6" => Digit6,
        "7" => Digit7,
        "Up" => ArrowUp,
        "Left" => ArrowLeft,
        "Down" => ArrowDown,
        "Right" => ArrowRight,
        "Escape" => Escape,
        _ => return Err(format!("`{name}` is not a key that scripts can press")),
    })
}

// Runs after the engine has cleared the input of the previous frame.
pub fn apply(
    mut pending: ResMut<Pending>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut wheel: ResMut<AccumulatedMouseScroll>,
    mut windows: Query<(Entity, &mut Window)>,
    mut resized: EventWriter<WindowResized>,
) {
    let Ok((id, mut window)) = windows.single_mut() else {
        return;
    };
    for input in pending.0.drain(..) {
        match input {
            Input::Key(key, true) => keys.press(key),
            Input::Key(key, false) => keys.release(key),
            Input::Button(button, true) => mouse.press(button),
            Input::Button(button, false) => mouse.release(button),
            Input::Cursor(at) => window.set_cursor_position(at),
            Input::Wheel(unit, y) => {
                *wheel = AccumulatedMouseScroll {
                    unit,
                    delta: Vec2::Y * y,
                }
            }
            Input::Size(size) => {
                window.resolution.set(size.x, size.y);
                resized.write(WindowResized {
                    window: id,
                    width: size.x,
                    height: size.y,
                });
            }
        }
    }
}
