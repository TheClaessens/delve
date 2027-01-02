// Turns a gamepad into what the game already reads: the left mouse button, keys, the wheel and
// the cursor, so every rule of placing, dragging and equipping holds for it too. Only walking
// has a resource of its own, because keys cannot walk slowly.
//
// Left stick or d-pad walks, the right stick moves the cursor, South or the right trigger is the
// left mouse button, East and Start are Escape, West is E, North is C and the shoulder buttons step
// through the hotbar.
use super::*;
use bevy::camera::RenderTarget;
use bevy::input::{
    ButtonState, InputSystems,
    keyboard::KeyboardInput,
    mouse::{AccumulatedMouseScroll, MouseButtonInput, MouseScrollUnit},
};
use bevy::picking::{
    PickingSystems,
    pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput},
};
use std::hash::Hash;

// Worn sticks rest up to about a tenth off center and may not reach the rim. The engine's own
// dead zone is smaller.
const DEAD: f32 = 0.15;
const FULL: f32 = 0.95;

// What the pad adds to the walking keys. Its length is at most 1 for a stick.
#[derive(Resource, Default)]
pub struct Stick(pub Vec2);

#[derive(Resource, Default)]
pub struct Pad {
    click: Hold,
    cancel: Hold,
    operate: Hold,
    craft: Hold,
    shoulders: [bool; 2],
    // The last walk written, so that a replayed one is left alone.
    walk: Vec2,
    // Where the stick left the cursor, without the rounding of the system.
    cursor: Option<Vec2>,
}

// A button that the pad shares with the mouse or keyboard.
#[derive(Default)]
struct Hold {
    pad: bool,
    device: bool,
}

impl Hold {
    fn update<T: Copy + Eq + Hash + Send + Sync>(
        &mut self,
        input: &mut ButtonInput<T>,
        button: T,
        pad: bool,
    ) {
        if pad && !self.pad {
            input.press(button);
        } else if !pad && self.pad && !self.device {
            input.release(button);
        } else if pad && input.just_released(button) && !input.pressed(button) {
            // The mouse or keyboard let go of what the pad still holds.
            input.press(button);
            input.clear_just_pressed(button);
            input.clear_just_released(button);
        }
        self.pad = pad;
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Pad>()
        .init_resource::<Stick>()
        .add_systems(
            PreUpdate,
            translate
                .after(InputSystems)
                .before(PickingSystems::ProcessInput),
        );
}

// A stick outside its dead zone, with a length from 0 to 1 in any direction.
fn deflection(raw: Vec2) -> Vec2 {
    raw.normalize_or_zero() * ((raw.length() - DEAD) / (FULL - DEAD)).clamp(0., 1.)
}

pub fn translate(
    mut pad: ResMut<Pad>,
    mut stick: ResMut<Stick>,
    gamepads: Query<&Gamepad>,
    mut clicks: MessageReader<MouseButtonInput>,
    mut typed: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut wheel: ResMut<AccumulatedMouseScroll>,
    // Real time, because the cursor also moves while a playtest is paused.
    time: Res<Time<Real>>,
    session: Res<Session>,
    mut windows: Query<(Entity, &mut Window)>,
    cameras: Query<(&Camera, &GlobalTransform, &RenderTarget), With<Camera2d>>,
    mut pointer: MessageWriter<PointerInput>,
) {
    use GamepadButton::*;
    let Ok((id, mut window)) = windows.single_mut() else {
        return;
    };
    let pad = &mut *pad;
    // The pause menu is clicked through picking, which follows the messages of a real mouse.
    let target = cameras.single().ok().and_then(|c| c.2.normalize(Some(id)));
    let mut tell = |position, action| {
        if let Some(target) = target.clone() {
            let location = Location { target, position };
            pointer.write(PointerInput::new(PointerId::Mouse, location, action));
        }
    };
    for event in clicks.read() {
        if event.button == MouseButton::Left {
            pad.click.device = event.state == ButtonState::Pressed;
        }
    }
    for event in typed.read() {
        let down = event.state == ButtonState::Pressed;
        match event.key_code {
            KeyCode::Escape => pad.cancel.device = down,
            KeyCode::KeyE => pad.operate.device = down,
            KeyCode::KeyC => pad.craft.device = down,
            _ => {}
        }
    }
    let focused = window.focused;
    if !focused {
        // Their releases may go to another window.
        (pad.cancel.device, pad.operate.device, pad.craft.device) = (false, false, false);
    }
    // A quick tap goes down and up within a frame, and still counts.
    let down = |button| {
        focused
            && gamepads
                .iter()
                .any(|g| g.pressed(button) || g.just_pressed(button))
    };

    let click = down(South) || down(RightTrigger2);
    if click != pad.click.pad
        && let Some(at) = window.cursor_position()
    {
        let button = PointerButton::Primary;
        tell(
            at,
            match click {
                true => PointerAction::Press(button),
                false => PointerAction::Release(button),
            },
        );
    }
    pad.click.update(&mut mouse, MouseButton::Left, click);
    pad.cancel
        .update(&mut keys, KeyCode::Escape, down(East) || down(Start));
    pad.operate.update(&mut keys, KeyCode::KeyE, down(West));
    pad.craft.update(&mut keys, KeyCode::KeyC, down(North));
    // One notch of the wheel, backward on the left and forward on the right.
    for (side, (button, notch)) in [(LeftTrigger, 1.), (RightTrigger, -1.)]
        .into_iter()
        .enumerate()
    {
        let held = down(button);
        if held && !pad.shoulders[side] {
            *wheel = AccumulatedMouseScroll {
                unit: MouseScrollUnit::Line,
                delta: Vec2::Y * notch,
            };
        }
        pad.shoulders[side] = held;
    }

    let (mut walk, mut aim) = (Vec2::ZERO, Vec2::ZERO);
    for g in gamepads.iter().filter(|_| focused) {
        let axis =
            |positive, negative| f32::from(g.pressed(positive)) - f32::from(g.pressed(negative));
        walk += deflection(g.left_stick());
        walk += Vec2::new(axis(DPadRight, DPadLeft), axis(DPadUp, DPadDown));
        aim += deflection(g.right_stick());
    }
    if walk != pad.walk {
        pad.walk = walk;
        stick.0 = walk;
    }

    // The system cursor follows, so leave it to the mouse while the stick rests.
    if aim == Vec2::ZERO {
        return;
    }
    let size = window.size();
    let from = match (window.cursor_position(), pad.cursor) {
        (Some(at), Some(last)) if at.distance(last) < 1. => last,
        (Some(at), _) => at,
        (None, _) => cameras
            .single()
            .ok()
            .and_then(|(camera, t, _)| {
                let player = pos(session.0.player).extend(0.);
                camera.world_to_viewport(t, player).ok()
            })
            .unwrap_or(size / 2.),
    };
    // Full deflection crosses the window in a second. Squared, so small tilts aim finely.
    let aim = aim.clamp_length_max(1.);
    let travel = aim * aim.length() * size.x * time.delta_secs().min(0.1);
    let to = (from + travel * Vec2::new(1., -1.)).clamp(Vec2::ZERO, size - 1.);
    window.set_cursor_position(Some(to));
    tell(to, PointerAction::Move { delta: to - from });
    pad.cursor = Some(to);
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::dev::input::Input;
    use crate::dev::stage::{FRAME, Stage};
    use bevy::input::mouse::MouseButtonInput;
    use simulation::{FEEDER, MACHINE};

    const LEFT: MouseButton = MouseButton::Left;

    fn stage() -> (Stage, Entity) {
        let mut game = simulation::test_game();
        game.hotbar.add(Item::Axe, 1);
        let mut stage = Stage::new(game, false).unwrap();
        let pad = stage.app().world_mut().spawn(Gamepad::default()).id();
        stage.frame(FRAME, vec![]);
        (stage, pad)
    }

    fn set(stage: &mut Stage, pad: Entity, button: GamepadButton, down: bool) {
        let mut gamepad = stage
            .app()
            .world_mut()
            .get_mut::<Gamepad>(pad)
            .expect("the pad is connected");
        if down {
            gamepad.digital_mut().press(button);
        } else {
            gamepad.digital_mut().release(button);
        }
    }

    #[test]
    fn the_pad_works_the_pause_menu() {
        use bevy::picking::pointer::PointerLocation;
        use pause::{Control, GameState};
        let (mut stage, pad) = stage();
        let tap = |stage: &mut Stage, button| {
            set(stage, pad, button, true);
            stage.frame(FRAME, vec![]);
            set(stage, pad, button, false);
            stage.frame(FRAME, vec![]);
            stage.frame(FRAME, vec![]);
        };
        let paused = |stage: &Stage| {
            *stage.world().resource::<State<GameState>>().get() == GameState::Paused
        };
        tap(&mut stage, GamepadButton::Start);
        assert!(paused(&stage));

        // Picking hears of the cursor that the stick moves.
        let stick = [GamepadAxis::RightStickX, GamepadAxis::RightStickY];
        tilt(&mut stage, pad, stick, Vec2::new(0.5, 0.5));
        stage.frame(FRAME, vec![]);
        tilt(&mut stage, pad, stick, Vec2::ZERO);
        stage.frame(FRAME, vec![]);
        let cursor = stage.cursor().unwrap();
        let world = stage.app().world_mut();
        let mut pointers = world.query::<&PointerLocation>();
        let heard = |p: &PointerLocation| p.location().is_some_and(|l| l.position == cursor);
        assert!(pointers.iter(world).any(heard));

        for control in [Control::Mute, Control::Play] {
            let at = stage.control(control, 0.).unwrap();
            stage.frame(FRAME, vec![Input::Cursor(Some(at))]);
            stage.frame(FRAME, vec![]);
            tap(&mut stage, GamepadButton::South);
        }
        assert!(stage.world().resource::<sound::Volume>().muted);
        assert!(!paused(&stage));
    }

    // Steers the cursor with the right stick until it is there.
    fn steer(stage: &mut Stage, pad: Entity, to: Vec2) {
        for _ in 0..600 {
            let from = stage.cursor().unwrap_or(Vec2::new(576., 360.));
            let way = (to - from) * Vec2::new(1., -1.);
            if way.length() < 8. {
                tilt(stage, pad, AIM, Vec2::ZERO);
                return run(stage, 2);
            }
            let tilted = DEAD + (FULL - DEAD) * (way.length() / 100.).clamp(0.1, 1.);
            tilt(stage, pad, AIM, way.normalize() * tilted);
            run(stage, 1);
        }
        panic!("the cursor did not arrive");
    }

    #[test]
    fn the_pad_opens_the_recipes_crafts_and_closes_them() {
        use simulation::Workplace;
        let (mut stage, pad) = stage();
        let game = &mut stage.app().world_mut().resource_mut::<Session>().0;
        game.player = Point(0., -6.);
        assert!(game.set_up(catalog::MachineKind::Bench, Point(1., -6.)));
        for (item, count) in [(Item::Wood, 10), (Item::Stone, 16)] {
            game.hotbar.add(item, count);
        }
        let bench = game.factory.machines.last().unwrap().id;
        let open = |stage: &Stage| stage.world().resource::<crafting::Crafting>().open;
        let tap = |stage: &mut Stage, button| {
            tap(stage, pad, button);
            run(stage, 1);
        };
        run(&mut stage, 2);

        tap(&mut stage, GamepadButton::West);
        assert_eq!(open(&stage), Some(Workplace::Machine(bench)));
        tap(&mut stage, GamepadButton::North);
        assert_eq!(open(&stage), Some(Workplace::Hands));
        tap(&mut stage, GamepadButton::West);
        assert_eq!(open(&stage), Some(Workplace::Machine(bench)));
        let furnace = stage.recipe(Item::Furnace).unwrap();
        steer(&mut stage, pad, furnace);
        tap(&mut stage, GamepadButton::South);
        run(&mut stage, 60);
        assert_eq!(stage.game().hotbar.count(Item::Furnace), 1);
        assert_eq!(stage.game().hotbar.count(Item::Wood), 6);
        tap(&mut stage, GamepadButton::West);
        assert_eq!(open(&stage), None);
        tap(&mut stage, GamepadButton::North);
        tap(&mut stage, GamepadButton::East);
        assert_eq!(open(&stage), None);
    }

    #[test]
    fn the_pad_wears_what_is_held_and_takes_it_off() {
        let (mut stage, pad) = stage();
        let game = &mut stage.app().world_mut().resource_mut::<Session>().0;
        game.hotbar.slots = default();
        game.hotbar.add(Item::HideCap, 1);
        tap(&mut stage, pad, GamepadButton::RightTrigger);
        assert_eq!(stage.game().hotbar.held(), Some(Item::HideCap));
        point(&mut stage, pad, Point(0., 0.));
        tap(&mut stage, pad, GamepadButton::South);
        assert_eq!(stage.game().worn.head, Some(Item::HideCap));
        assert_eq!(stage.game().hotbar.held(), None);
        let slot = stage.worn_slot(catalog::Place::Head);
        steer(&mut stage, pad, slot);
        tap(&mut stage, pad, GamepadButton::South);
        assert_eq!(stage.game().worn.head, None);
        assert_eq!(stage.game().hotbar.count(Item::HideCap), 1);
    }

    #[test]
    fn the_pad_swings_at_the_enemy_that_the_right_stick_points_at() {
        let (mut stage, pad) = stage();
        let game = &mut stage.app().world_mut().resource_mut::<Session>().0;
        game.player = Point(20., 0.);
        game.hotbar.slots = default();
        game.hotbar.add(Item::BronzeSword, 1);
        game.enemies.add(catalog::EnemyKind::Boar, Point(21., 0.));
        tap(&mut stage, pad, GamepadButton::RightTrigger);
        point(&mut stage, pad, Point(21., 0.));
        // It has wandered off by now.
        let game = &mut stage.app().world_mut().resource_mut::<Session>().0;
        game.enemies.list[0].at = Point(21., 0.);
        tap(&mut stage, pad, GamepadButton::South);
        run(&mut stage, 20);
        assert_eq!(stage.game().enemies.list[0].hurt, 4.);
    }

    fn tilt(stage: &mut Stage, pad: Entity, [x, y]: [GamepadAxis; 2], to: Vec2) {
        let mut gamepad = stage.app().world_mut().get_mut::<Gamepad>(pad).unwrap();
        gamepad.analog_mut().set(x, to.x);
        gamepad.analog_mut().set(y, to.y);
    }

    const WALK: [GamepadAxis; 2] = [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY];
    const AIM: [GamepadAxis; 2] = [GamepadAxis::RightStickX, GamepadAxis::RightStickY];

    fn run(stage: &mut Stage, frames: u32) {
        for _ in 0..frames {
            stage.frame(FRAME, vec![]);
        }
    }

    fn tap(stage: &mut Stage, pad: Entity, button: GamepadButton) {
        set(stage, pad, button, true);
        run(stage, 1);
        set(stage, pad, button, false);
        run(stage, 1);
    }

    // Steers the cursor onto a tile with the right stick.
    fn point(stage: &mut Stage, pad: Entity, at: Point) {
        for _ in 0..200 {
            let goal = stage.screen(at).unwrap();
            let size = stage.size();
            let away = stage.cursor().map_or(Vec2::X * size.x, |c| goal - c);
            if away.length() < 6. {
                tilt(stage, pad, AIM, Vec2::ZERO);
                run(stage, 1);
                return;
            }
            let push = (away.length() / 200.).clamp(0.3, 1.);
            tilt(stage, pad, AIM, away.normalize() * Vec2::new(push, -push));
            run(stage, 1);
        }
        panic!("the cursor did not reach {at:?}");
    }

    fn mouse(stage: &Stage) -> &ButtonInput<MouseButton> {
        stage.app_ref().world().resource()
    }

    // What the window system sends, unlike the injected input of a script.
    fn device(stage: &mut Stage, state: ButtonState) {
        let world = stage.app().world_mut();
        let window = world
            .query_filtered::<Entity, With<Window>>()
            .single(world)
            .unwrap();
        world.write_message(MouseButtonInput {
            button: LEFT,
            state,
            window,
        });
        stage.frame(FRAME, vec![]);
    }

    #[test]
    fn the_left_stick_sets_the_walking_speed_and_the_dpad_walks() {
        let (mut stage, pad) = stage();
        let mut walk = |to: Vec2| {
            let from = stage.game().player;
            tilt(&mut stage, pad, WALK, to);
            run(&mut stage, 10);
            tilt(&mut stage, pad, WALK, Vec2::ZERO);
            run(&mut stage, 1);
            let now = stage.game().player;
            Vec2::new(now.0 - from.0, now.1 - from.1)
        };
        let full = walk(Vec2::Y);
        assert!(full.y > 0.5);
        // Halfway between the dead zone and the rim.
        assert!((walk(-Vec2::Y * 0.55) + full * 0.5).length() < 0.001);
        assert_eq!(walk(Vec2::splat(0.08)), Vec2::ZERO);
        // A corner of a square stick is no faster than straight ahead.
        assert!((walk(Vec2::ONE).length() - full.length()).abs() < 0.001);

        let x = stage.game().player.0;
        set(&mut stage, pad, GamepadButton::DPadLeft, true);
        run(&mut stage, 10);
        assert!(stage.game().player.0 < x - 0.5);
        let world = stage.app().world_mut();
        let worker = world
            .query_filtered::<&Sprite, With<Worker>>()
            .single(world)
            .unwrap();
        assert!(worker.flip_x);
    }

    #[test]
    fn the_right_stick_moves_the_cursor_from_the_player() {
        let (mut stage, pad) = stage();
        assert_eq!(stage.cursor(), None);
        tilt(&mut stage, pad, AIM, Vec2::splat(0.08));
        run(&mut stage, 10);
        assert_eq!(stage.cursor(), None);

        let player = stage.game().player;
        let player = stage.screen(player).unwrap();
        tilt(&mut stage, pad, AIM, Vec2::X * 0.16);
        run(&mut stage, 1);
        assert!(stage.cursor().unwrap().distance(player) < 0.01);

        // Half a second at full tilt covers half the window.
        let size = stage.size();
        stage.frame(FRAME, vec![Input::Cursor(Some(Vec2::new(10., 100.)))]);
        tilt(&mut stage, pad, AIM, Vec2::X);
        run(&mut stage, 30);
        let travelled = stage.cursor().unwrap().x - 10.;
        assert!((travelled / size.x - 0.5).abs() < 0.03, "{travelled}");
        run(&mut stage, 60);
        assert_eq!(stage.cursor().unwrap().x, size.x - 1.);

        tilt(&mut stage, pad, AIM, Vec2::Y);
        stage.frame(FRAME, vec![Input::Focus(false)]);
        let before = stage.cursor();
        run(&mut stage, 10);
        assert_eq!(stage.cursor(), before);
    }

    #[test]
    fn the_buttons_place_connect_operate_and_cancel() {
        use GamepadButton::*;
        let (mut stage, pad) = stage();
        // The shoulders walk the hotbar both ways.
        tap(&mut stage, pad, RightTrigger);
        assert_eq!(stage.game().hotbar.held(), Some(Item::Feeder));
        tap(&mut stage, pad, RightTrigger);
        assert_eq!(stage.game().hotbar.held(), Some(Item::Mill));
        tap(&mut stage, pad, LeftTrigger);
        assert_eq!(stage.game().hotbar.held(), Some(Item::Feeder));
        tap(&mut stage, pad, East);
        assert_eq!(stage.game().hotbar.held(), None);

        tap(&mut stage, pad, RightTrigger);
        point(&mut stage, pad, FEEDER);
        tap(&mut stage, pad, South);
        assert_eq!(stage.game().spots()[0], Some(FEEDER));
        for _ in 0..2 {
            tap(&mut stage, pad, RightTrigger);
        }
        point(&mut stage, pad, MACHINE);
        tap(&mut stage, pad, RightTrigger2);
        assert_eq!(stage.game().spots()[1], Some(MACHINE));

        // The press lasts one frame while the button is held.
        point(&mut stage, pad, FEEDER);
        set(&mut stage, pad, South, true);
        run(&mut stage, 1);
        assert!(mouse(&stage).just_pressed(LEFT));
        run(&mut stage, 1);
        assert!(mouse(&stage).pressed(LEFT) && !mouse(&stage).just_pressed(LEFT));
        point(&mut stage, pad, Point(0., 0.));
        point(&mut stage, pad, MACHINE);
        set(&mut stage, pad, South, false);
        run(&mut stage, 1);
        assert!(stage.game().belt().route.len() > 2);

        let game = &mut stage.app().world_mut().resource_mut::<Session>().0;
        game.hotbar.add(Item::Wood, 2);
        game.player = Point(FEEDER.0, FEEDER.1 - 1.);
        tap(&mut stage, pad, West);
        assert_eq!(stage.game().hotbar.count(Item::Wood), 0);
    }

    #[test]
    fn the_pad_harvests_what_the_right_stick_points_at() {
        use crate::catalog::SourceKind;
        let mut game = simulation::test_game();
        game.put(SourceKind::Mushroom, -1, -2);
        game.hotbar.add(Item::Axe, 1);
        let mut stage = Stage::new(game, false).unwrap();
        let pad = stage.app().world_mut().spawn(Gamepad::default()).id();
        stage.frame(FRAME, vec![]);
        let stands = |stage: &Stage| stage.game().sources.last().unwrap().stands();
        // Without a cursor there is nothing under it.
        tap(&mut stage, pad, GamepadButton::West);
        assert!(stands(&stage));
        point(&mut stage, pad, Point(-1., -2.));
        tap(&mut stage, pad, GamepadButton::West);
        assert!(!stands(&stage));
        run(&mut stage, 120);
        assert_eq!(stage.game().hotbar.count(Item::Mushroom), 1);
    }

    #[test]
    fn the_pad_never_lets_go_of_what_the_mouse_holds() {
        let (mut stage, pad) = stage();
        let south = GamepadButton::South;
        for mouse_first in [true, false] {
            if mouse_first {
                device(&mut stage, ButtonState::Pressed);
                set(&mut stage, pad, south, true);
                run(&mut stage, 1);
            } else {
                set(&mut stage, pad, south, true);
                run(&mut stage, 1);
                device(&mut stage, ButtonState::Pressed);
            }
            set(&mut stage, pad, south, false);
            run(&mut stage, 1);
            assert!(mouse(&stage).pressed(LEFT), "{mouse_first}");
            device(&mut stage, ButtonState::Released);
            assert!(!mouse(&stage).pressed(LEFT));

            // The other way around, the mouse does not end the hold of the pad.
            set(&mut stage, pad, south, true);
            run(&mut stage, 1);
            device(&mut stage, ButtonState::Pressed);
            device(&mut stage, ButtonState::Released);
            let held = mouse(&stage);
            assert!(held.pressed(LEFT) && !held.just_released(LEFT) && !held.just_pressed(LEFT));
            set(&mut stage, pad, south, false);
            run(&mut stage, 1);
            assert!(mouse(&stage).just_released(LEFT));
        }
        // Nothing of the pad reaches a window in the background.
        stage.frame(FRAME, vec![Input::Focus(false)]);
        set(&mut stage, pad, south, true);
        run(&mut stage, 1);
        assert!(!mouse(&stage).pressed(LEFT));
    }
}
