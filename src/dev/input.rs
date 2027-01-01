// Player input as plain data, so scripts can play the game without a keyboard or mouse.
use super::scenario::{number, point};
use super::*;
use KeyCode::*;
use bevy::input::gestures::PinchGesture;
use bevy::input::keyboard::Key;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::window::WindowResized;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Key(KeyCode, bool),
    Button(MouseButton, bool),
    // Logical pixels from the top left, or nothing when the cursor is outside the window.
    Cursor(Option<Vec2>),
    Wheel(MouseScrollUnit, f32),
    // A character of the zoom keys, as the layout types it.
    Typed(char, bool),
    Pinch(f32),
    Size(Vec2),
    Focus(bool),
}

// What happens in the coming frame.
#[derive(Resource, Default)]
pub struct Pending(pub Vec<Input>);

// Backspace is missing on purpose: it restarts a playtest, and that starts a new recording.
const KEYS: &[(&str, KeyCode)] = &[
    ("A", KeyA),
    ("B", KeyB),
    ("C", KeyC),
    ("D", KeyD),
    ("E", KeyE),
    ("F", KeyF),
    ("G", KeyG),
    ("H", KeyH),
    ("I", KeyI),
    ("J", KeyJ),
    ("K", KeyK),
    ("L", KeyL),
    ("M", KeyM),
    ("N", KeyN),
    ("O", KeyO),
    ("P", KeyP),
    ("Q", KeyQ),
    ("R", KeyR),
    ("S", KeyS),
    ("T", KeyT),
    ("U", KeyU),
    ("V", KeyV),
    ("W", KeyW),
    ("X", KeyX),
    ("Y", KeyY),
    ("Z", KeyZ),
    ("0", Digit0),
    ("1", Digit1),
    ("2", Digit2),
    ("3", Digit3),
    ("4", Digit4),
    ("5", Digit5),
    ("6", Digit6),
    ("7", Digit7),
    ("8", Digit8),
    ("9", Digit9),
    ("Pad0", Numpad0),
    ("Pad1", Numpad1),
    ("Pad2", Numpad2),
    ("Pad3", Numpad3),
    ("Pad4", Numpad4),
    ("Pad5", Numpad5),
    ("Pad6", Numpad6),
    ("Pad7", Numpad7),
    ("Pad8", Numpad8),
    ("Pad9", Numpad9),
    ("Up", ArrowUp),
    ("Left", ArrowLeft),
    ("Down", ArrowDown),
    ("Right", ArrowRight),
    ("Escape", Escape),
    ("Space", Space),
    ("Enter", Enter),
    ("Tab", Tab),
    ("Shift", ShiftLeft),
    ("RightShift", ShiftRight),
    ("Control", ControlLeft),
    ("Alt", AltLeft),
    ("RightControl", ControlRight),
    ("Command", SuperLeft),
    ("RightCommand", SuperRight),
];

const BUTTONS: &[(&str, MouseButton)] = &[
    ("mouse", MouseButton::Left),
    ("right-mouse", MouseButton::Right),
    ("middle-mouse", MouseButton::Middle),
];

pub fn key(name: &str) -> Result<KeyCode, String> {
    KEYS.iter()
        .find(|k| k.0 == name)
        .map(|k| k.1)
        .ok_or(format!("`{name}` is not a key that scripts can press"))
}

// One word of a `frame` step. Keys outside the table do nothing in the game.
pub fn write(input: Input) -> Option<String> {
    let sign = |down| if down { '+' } else { '-' };
    Some(match input {
        Input::Key(key, down) => {
            let name = KEYS.iter().find(|k| k.1 == key)?.0;
            format!("{}{name}", sign(down))
        }
        Input::Button(button, down) => {
            let name = BUTTONS.iter().find(|b| b.1 == button)?.0;
            format!("{}{name}", sign(down))
        }
        Input::Cursor(Some(at)) => format!("cursor:{},{}", at.x, at.y),
        Input::Cursor(None) => "cursor:none".into(),
        Input::Wheel(MouseScrollUnit::Line, y) => format!("lines:{y}"),
        Input::Wheel(MouseScrollUnit::Pixel, y) => format!("pixels:{y}"),
        Input::Typed(c, down) => format!("typed:{}{c}", sign(down)),
        Input::Pinch(amount) => format!("pinch:{amount}"),
        Input::Size(size) => format!("size:{},{}", size.x, size.y),
        Input::Focus(true) => "focus".into(),
        Input::Focus(false) => "blur".into(),
    })
}

pub fn parse(word: &str) -> Result<Input, String> {
    let vector = |text| point(text).map(|p| Vec2::new(p.0, p.1));
    if let Some((kind, value)) = word.split_once(':') {
        return Ok(match (kind, value) {
            ("cursor", "none") => Input::Cursor(None),
            ("cursor", at) => Input::Cursor(Some(vector(at)?)),
            ("lines", y) => Input::Wheel(MouseScrollUnit::Line, number(y)?),
            ("pixels", y) => Input::Wheel(MouseScrollUnit::Pixel, number(y)?),
            ("typed", typed) => {
                let mut letters = typed.chars();
                let down = letters.next() == Some('+');
                match (letters.next(), letters.next()) {
                    (Some(c), None) => Input::Typed(c, down),
                    _ => return Err(format!("`{word}` is not a recorded input")),
                }
            }
            ("pinch", amount) => Input::Pinch(number(amount)?),
            ("size", size) => Input::Size(vector(size)?),
            _ => return Err(format!("`{word}` is not a recorded input")),
        });
    }
    let (name, down) = match (word.strip_prefix('+'), word.strip_prefix('-')) {
        (Some(name), _) => (name, true),
        (_, Some(name)) => (name, false),
        _ if word == "focus" => return Ok(Input::Focus(true)),
        _ if word == "blur" => return Ok(Input::Focus(false)),
        _ => return Err(format!("`{word}` is not a recorded input")),
    };
    match BUTTONS.iter().find(|b| b.0 == name) {
        Some(button) => Ok(Input::Button(button.1, down)),
        None => Ok(Input::Key(key(name)?, down)),
    }
}

// Runs after the engine has cleared the input of the previous frame.
pub fn apply(
    mut pending: ResMut<Pending>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut characters: ResMut<ButtonInput<Key>>,
    mut pinches: MessageWriter<PinchGesture>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut wheel: ResMut<AccumulatedMouseScroll>,
    mut windows: Query<(Entity, &mut Window)>,
    mut resized: MessageWriter<WindowResized>,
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
            Input::Typed(c, true) => characters.press(zoom::character(c)),
            Input::Typed(c, false) => characters.release(zoom::character(c)),
            Input::Pinch(amount) => {
                pinches.write(PinchGesture(amount));
            }
            Input::Focus(focused) => window.focused = focused,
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
