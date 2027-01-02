// Writes down everything the player does. The file is a scenario whose script has one `frame`
// step for each frame, so the test, snap and video commands can play it again.
use super::input::{Input, parse, write};
use super::live::Live;
use super::*;
use bevy::input::gestures::PinchGesture;
use bevy::input::keyboard::Key;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Resource)]
pub struct Recorder {
    pub folder: PathBuf,
    // Written without a buffer, so the file is complete after a crash.
    file: Option<File>,
    cursor: Option<Vec2>,
    size: Vec2,
    focused: bool,
    stick: Vec2,
}

pub fn install(app: &mut App, folder: &Path) {
    app.insert_resource(Recorder {
        folder: folder.into(),
        file: None,
        cursor: None,
        size: Vec2::ZERO,
        focused: true,
        stick: Vec2::ZERO,
    })
    .add_systems(
        Update,
        (record, report)
            .chain()
            .after(live::controls)
            .before(crate::play),
    );
}

impl Recorder {
    fn latest(&self) -> PathBuf {
        self.folder.join("latest.txt")
    }

    // Starts a new recording from the setup of a scenario.
    pub fn begin(&mut self, setup: &str) {
        self.cursor = None;
        self.size = Vec2::ZERO;
        self.focused = true;
        self.stick = Vec2::ZERO;
        self.file = None;
        let file = fs::create_dir_all(&self.folder).and_then(|_| File::create(self.latest()));
        match file {
            Ok(file) => self.file = Some(file),
            Err(e) => eprintln!("This session is not recorded: {e}"),
        }
        self.line(&format!("{}\n---", setup.trim_end()));
    }

    fn line(&mut self, text: &str) {
        if let Some(file) = &mut self.file
            && let Err(e) = file.write_all(format!("{text}\n").as_bytes())
        {
            eprintln!("The recording stopped: {e}");
            self.file = None;
        }
    }

    // Copies the recording so far to a file of its own.
    fn save(&self, state: &str) -> Result<PathBuf, String> {
        let path = (1..)
            .map(|n| self.folder.join(format!("report-{n}.txt")))
            .find(|path| !path.exists())
            .unwrap();
        let text = fs::read_to_string(self.latest()).map_err(|e| e.to_string())?;
        fs::write(&path, format!("{text}# The game then: {state}\n")).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

fn record(
    mut recorder: ResMut<Recorder>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    stick: Res<gamepad::Stick>,
    characters: Res<ButtonInput<Key>>,
    mut pinches: MessageReader<PinchGesture>,
    windows: Query<&Window>,
) {
    let Ok(window) = windows.single() else { return };
    let mut inputs = vec![];
    if recorder.size != window.size() {
        recorder.size = window.size();
        inputs.push(Input::Size(window.size()));
    }
    if recorder.focused != window.focused {
        recorder.focused = window.focused;
        inputs.push(Input::Focus(window.focused));
    }
    if recorder.cursor != window.cursor_position() {
        recorder.cursor = window.cursor_position();
        inputs.push(Input::Cursor(recorder.cursor));
    }
    if recorder.stick != stick.0 {
        recorder.stick = stick.0;
        inputs.push(Input::Stick(stick.0));
    }
    // A quick tap goes down and up in one frame. What is down at the end comes last.
    for down in [false, true] {
        let keys = keys
            .get_just_pressed()
            .filter(|&&k| keys.pressed(k) == down)
            .flat_map(|&k| [Input::Key(k, !down), Input::Key(k, down)])
            .chain(
                keys.get_just_released()
                    .filter(|&&k| !down && !keys.just_pressed(k))
                    .map(|&k| Input::Key(k, false)),
            );
        inputs.extend(keys);
        let buttons = mouse
            .get_just_pressed()
            .filter(|&&b| mouse.pressed(b) == down)
            .flat_map(|&b| [Input::Button(b, !down), Input::Button(b, down)])
            .chain(
                mouse
                    .get_just_released()
                    .filter(|&&b| !down && !mouse.just_pressed(b))
                    .map(|&b| Input::Button(b, false)),
            );
        inputs.extend(buttons);
        for (c, _) in zoom::CHARACTERS {
            let key = zoom::character(c);
            let pressed = characters.pressed(key.clone());
            if characters.just_pressed(key.clone()) && pressed == down {
                inputs.extend([Input::Typed(c, !down), Input::Typed(c, down)]);
            } else if !down
                && characters.just_released(key.clone())
                && !characters.just_pressed(key)
            {
                inputs.push(Input::Typed(c, false));
            }
        }
    }
    if wheel.delta.y != 0. {
        inputs.push(Input::Wheel(wheel.unit, wheel.delta.y));
    }
    inputs.extend(pinches.read().map(|p| Input::Pinch(p.0)));
    let mut line = format!("frame {}", time.delta().as_nanos());
    for input in inputs.into_iter().filter_map(write) {
        line.push(' ');
        line.push_str(&input);
    }
    recorder.line(&line);
}

fn report(
    mut commands: Commands,
    recorder: Res<Recorder>,
    session: Res<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mut live: ResMut<Live>,
) {
    if !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    match recorder.save(&script::describe(&session.0)) {
        Ok(path) => {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path.with_extension("png")));
            println!("Saved {}", path.display());
            live.saved = path.file_stem().map(|n| n.to_string_lossy().into_owned());
        }
        Err(problem) => eprintln!("The report was not saved: {problem}"),
    }
}

// The time and input of a `frame` step.
pub fn frame(words: &[&str]) -> Result<(Duration, Vec<Input>), String> {
    let [time, inputs @ ..] = words else {
        return Err("a frame needs a duration in nanoseconds".into());
    };
    let time = Duration::from_nanos(scenario::number(time)?);
    let inputs: Result<_, _> = inputs.iter().map(|word| parse(word)).collect();
    Ok((time, inputs?))
}

#[cfg(test)]
mod tests {
    use super::super::stage::Stage;
    use super::*;
    use crate::hotbar::ROW;
    use crate::simulation::REACH;
    use pause::Control;
    use sound::Volume;

    fn exact(g: &Game) -> String {
        let sources: f32 = g.sources.iter().map(|t| t.cooldown).sum();
        let (x, y) = (g.player.0.to_bits(), g.player.1.to_bits());
        let factory = (&g.factory.machines, &g.factory.belts);
        let loot = &g.drops;
        format!(
            "{x} {y} {sources} {factory:?} {loot:?} {}",
            script::describe(g)
        )
    }

    // Plays with uneven frames, several inputs in one frame and every kind of input.
    #[test]
    fn a_recording_plays_back_to_exactly_the_same_game() {
        let folder = std::env::temp_dir().join(format!("delve-recording-{}", std::process::id()));
        let setup = Scenario::load("chop-in-the-woods").unwrap();
        let mut stage = Stage::new(setup.build().unwrap(), false).unwrap();
        live::install(
            stage.app(),
            Some(Scenario::path("chop-in-the-woods")),
            &folder,
        );
        // Above the crown of the tree in front, so the tree beside the player takes it.
        let tree = stage.screen(Point(1., -1.4)).unwrap();
        let left = MouseButton::Left;
        let (w, a) = (KeyCode::KeyW, KeyCode::KeyA);
        // The first and the last slot of the first row in a window of 900 by 600.
        let slots = [178., 722.].map(|x| Input::Cursor(Some(Vec2::new(x, 558.))));
        let click = vec![Input::Button(left, true), Input::Button(left, false)];
        let d = KeyCode::KeyD;
        let script: Vec<(usize, Vec<Input>)> = vec![
            (3, vec![]),
            (1, vec![Input::Cursor(Some(tree))]),
            // Three swings fell the tree. Then wait for the logs and walk up to them.
            (40, click.clone()),
            (40, click.clone()),
            (60, click),
            (12, vec![Input::Key(d, true)]),
            (30, vec![Input::Key(d, false)]),
            (30, vec![Input::Key(a, true), Input::Key(w, true)]),
            (1, vec![Input::Key(a, false), Input::Key(a, true)]),
            (9, vec![Input::Key(KeyCode::KeyO, true)]),
            (5, vec![Input::Size(Vec2::new(900., 600.))]),
            (2, vec![slots[0]]),
            (2, vec![Input::Button(left, true)]),
            (2, vec![slots[1]]),
            (2, vec![Input::Button(left, false)]),
            (
                2,
                vec![Input::Wheel(
                    bevy::input::mouse::MouseScrollUnit::Pixel,
                    -57.3,
                )],
            ),
            (3, vec![Input::Focus(false), Input::Key(w, false)]),
            (3, vec![Input::Focus(true), Input::Cursor(None)]),
            (40, vec![Input::Key(a, false)]),
            (3, vec![Input::Typed('-', true)]),
            (9, vec![Input::Typed('-', false)]),
            (1, vec![Input::Key(KeyCode::SuperLeft, true)]),
            (
                3,
                vec![Input::Wheel(bevy::input::mouse::MouseScrollUnit::Line, -1.)],
            ),
            (1, vec![Input::Key(KeyCode::SuperLeft, false)]),
            (1, vec![Input::Pinch(0.3), Input::Pinch(0.21)]),
            (2, vec![Input::Pinch(0.07)]),
        ];
        let mut n = 0;
        for (frames, mut inputs) in script {
            for _ in 0..frames {
                n += 1;
                let time = Duration::from_nanos(7_000_003 + n * n * 1_234_577 % 30_000_000);
                stage.frame(time, std::mem::take(&mut inputs));
            }
        }
        assert!(stage.game().hotbar.slots[ROW - 1].is_some());
        assert!(script::describe(stage.game()).contains("3 wood"));
        stage.frame(Duration::ZERO, vec![Input::Key(KeyCode::KeyB, true)]);

        replays(&folder, &stage);
    }

    // Saves a report of the session so far, plays it back and compares where both ended.
    fn replays(folder: &Path, stage: &Stage) -> Run {
        let recording = Scenario::read(&folder.join("report-1.txt")).unwrap();
        let mut run = Run::new(&recording, None).unwrap();
        run.play(&recording).unwrap();
        assert_eq!(exact(run.stage.game()), exact(stage.game()));
        // The last pinch has not settled, so this also compares a size between levels.
        assert_eq!(run.stage.zoom().to_bits(), stage.zoom().to_bits());
        fs::remove_dir_all(folder).unwrap();
        run
    }

    // Pauses twice, works the panel with the mouse and plays on after each pause.
    #[test]
    fn a_recording_with_pauses_plays_back_to_exactly_the_same_game() {
        let folder = std::env::temp_dir().join(format!("delve-pause-{}", std::process::id()));
        let setup = Scenario::load("production-line").unwrap();
        let mut stage = Stage::new(setup.build().unwrap(), false).unwrap();
        live::install(
            stage.app(),
            Some(Scenario::path("production-line")),
            &folder,
        );
        let mut n = 0;
        let mut frames = |stage: &mut Stage, count: usize, mut inputs: Vec<Input>| {
            for _ in 0..count {
                n += 1;
                let time = Duration::from_nanos(7_000_003 + n * n * 1_234_577 % 30_000_000);
                stage.frame(time, std::mem::take(&mut inputs));
            }
        };
        let (escape, load, walk) = (KeyCode::Escape, KeyCode::KeyE, KeyCode::KeyD);
        let left = MouseButton::Left;
        let tap = vec![Input::Button(left, true), Input::Button(left, false)];

        frames(&mut stage, 3, vec![]);
        frames(&mut stage, 3, vec![Input::Key(load, true)]);
        frames(&mut stage, 90, vec![Input::Key(load, false)]);
        frames(&mut stage, 1, vec![Input::Key(escape, true)]);
        frames(&mut stage, 20, vec![Input::Key(escape, false)]);
        let from = stage.control(Control::Volume, 1.).unwrap();
        let to = stage.control(Control::Volume, 0.3).unwrap();
        frames(&mut stage, 2, vec![Input::Cursor(Some(from))]);
        frames(&mut stage, 2, vec![Input::Button(left, true)]);
        frames(&mut stage, 2, vec![Input::Cursor(Some(to))]);
        frames(&mut stage, 2, vec![Input::Button(left, false)]);
        let mute = stage.control(Control::Mute, 0.).unwrap();
        frames(&mut stage, 2, vec![Input::Cursor(Some(mute))]);
        frames(&mut stage, 2, tap.clone());
        let play = stage.control(Control::Play, 0.).unwrap();
        frames(&mut stage, 2, vec![Input::Cursor(Some(play))]);
        frames(&mut stage, 2, tap);
        frames(&mut stage, 20, vec![Input::Key(walk, true)]);
        frames(&mut stage, 1, vec![Input::Key(escape, true)]);
        // Still walking, which the menu does not let through.
        frames(&mut stage, 20, vec![Input::Key(escape, false)]);
        frames(&mut stage, 1, vec![Input::Key(escape, true)]);
        frames(&mut stage, 20, vec![Input::Key(escape, false)]);
        frames(&mut stage, 5, vec![Input::Key(walk, false)]);
        stage.frame(Duration::ZERO, vec![Input::Key(KeyCode::KeyB, true)]);

        let sound = |stage: &Stage| {
            let volume = stage.world().resource::<Volume>();
            (volume.level, volume.muted)
        };
        assert_eq!(sound(&stage), (0.3, true));
        let run = replays(&folder, &stage);
        assert_eq!(sound(&run.stage), sound(&stage));
    }

    #[test]
    fn a_walk_into_the_wild_replays_exactly() {
        let folder = std::env::temp_dir().join(format!("delve-wild-{}", std::process::id()));
        let mut stage = Stage::new(Game::new(), false).unwrap();
        live::install(stage.app(), None, &folder);
        let click = [true, false].map(|down| Input::Button(MouseButton::Left, down));
        let mut n = 0;
        let (mut hurt, mut struck) = (false, false);
        // To the open lane, along it to the east, and a stand there.
        let (w, d, stand) = (KeyCode::KeyW, KeyCode::KeyD, KeyCode::ShiftLeft);
        for key in [w, d, stand] {
            let there = |p: Point| key == w && p.1 > -0.1 || key == d && p.0 > 20.;
            stage.frame(Duration::ZERO, vec![Input::Key(key, true)]);
            for _ in 0..500 {
                if there(stage.game().player) {
                    break;
                }
                n += 1;
                let time = Duration::from_nanos(7_000_003 + n * n * 1_234_577 % 30_000_000);
                // At whoever comes close, with bare hands.
                let game = stage.game();
                let near = |e: &&enemies::Enemy| e.at.distance(game.player) < REACH;
                let at = game.enemies.list.iter().find(near).map(|e| e.at);
                let mut inputs = vec![];
                if let Some(at) = at {
                    inputs.push(Input::Cursor(Some(stage.screen(at).unwrap())));
                    inputs.extend(click);
                }
                stage.frame(time, inputs);
                let game = stage.game();
                hurt |= game.hurt > 0.;
                struck |= game.enemies.list.iter().any(|e| e.hurt > 0.);
            }
            stage.frame(Duration::ZERO, vec![Input::Key(key, false)]);
        }
        assert!(hurt && struck);
        stage.frame(Duration::ZERO, vec![Input::Key(KeyCode::KeyB, true)]);
        let run = replays(&folder, &stage);
        assert_eq!(run.stage.game().enemies, stage.game().enemies);
    }

    #[test]
    fn a_game_with_crafting_replays_exactly() {
        let folder = std::env::temp_dir().join(format!("delve-crafting-{}", std::process::id()));
        let setup = Scenario::load("crafting").unwrap();
        let mut stage = Stage::new(setup.build().unwrap(), false).unwrap();
        live::install(stage.app(), Some(Scenario::path("crafting")), &folder);
        let frames = |stage: &mut Stage, count: usize, mut inputs: Vec<Input>| {
            for i in 0..count {
                let time = Duration::from_nanos(7_000_003 + i as u64 * 1_234_577);
                stage.frame(time, std::mem::take(&mut inputs));
            }
        };
        let left = MouseButton::Left;
        frames(&mut stage, 3, vec![]);
        frames(&mut stage, 3, vec![Input::Key(KeyCode::KeyC, true)]);
        frames(&mut stage, 3, vec![Input::Key(KeyCode::KeyC, false)]);
        let axe = stage.recipe(Item::Axe).unwrap();
        frames(&mut stage, 3, vec![Input::Cursor(Some(axe))]);
        frames(&mut stage, 3, vec![Input::Button(left, true)]);
        frames(&mut stage, 60, vec![Input::Button(left, false)]);
        assert_eq!(stage.game().hotbar.count(Item::Axe), 2);
        let button = stage.craft_button();
        frames(&mut stage, 3, vec![Input::Cursor(Some(button))]);
        frames(&mut stage, 3, vec![Input::Button(left, true)]);
        frames(&mut stage, 3, vec![Input::Button(left, false)]);
        stage.frame(Duration::ZERO, vec![Input::Key(KeyCode::KeyB, true)]);

        let run = replays(&folder, &stage);
        let open = |stage: &Stage| stage.world().resource::<crafting::Crafting>().open;
        assert_eq!((open(&run.stage), open(&stage)), (None, None));
    }

    #[test]
    fn a_game_played_with_a_pad_replays_exactly() {
        let folder = std::env::temp_dir().join(format!("delve-pad-{}", std::process::id()));
        let setup = Scenario::load("chop-in-the-woods").unwrap();
        let mut stage = Stage::new(setup.build().unwrap(), false).unwrap();
        live::install(
            stage.app(),
            Some(Scenario::path("chop-in-the-woods")),
            &folder,
        );
        let pad = stage.app().world_mut().spawn(Gamepad::default()).id();
        let (mut n, mut start) = (0, None);
        // Walking slowly at changing angles, aiming, swinging and stepping through the bar.
        let script = [
            (40, Vec2::new(0.3, 0.55), Vec2::ZERO, None),
            (20, Vec2::new(-0.71, 0.2), Vec2::new(0.4, -0.3), None),
            (5, Vec2::ZERO, Vec2::ZERO, Some(GamepadButton::South)),
            (25, Vec2::new(0.1, -0.9), Vec2::new(-0.9, 0.7), None),
            (5, Vec2::ZERO, Vec2::ZERO, Some(GamepadButton::RightTrigger)),
            (5, Vec2::ZERO, Vec2::ZERO, Some(GamepadButton::DPadLeft)),
        ];
        for (frames, walk, aim, button) in script {
            let mut gamepad = stage.app().world_mut().get_mut::<Gamepad>(pad).unwrap();
            gamepad.digital_mut().release_all();
            if let Some(button) = button {
                gamepad.digital_mut().press(button);
            }
            let analog = gamepad.analog_mut();
            analog.set(GamepadAxis::LeftStickX, walk.x);
            analog.set(GamepadAxis::LeftStickY, walk.y);
            analog.set(GamepadAxis::RightStickX, aim.x);
            analog.set(GamepadAxis::RightStickY, aim.y);
            for _ in 0..frames {
                n += 1;
                let time = Duration::from_nanos(7_000_003 + n * n * 1_234_577 % 30_000_000);
                stage.frame(time, vec![]);
                start.get_or_insert(stage.game().player);
            }
        }
        assert_ne!(Some(stage.game().player), start);
        assert!(stage.cursor().is_some());
        stage.frame(Duration::ZERO, vec![Input::Key(KeyCode::KeyB, true)]);

        let recording = Scenario::read(&folder.join("report-1.txt")).unwrap();
        let mut run = Run::new(&recording, None).unwrap();
        run.play(&recording).unwrap();
        assert_eq!(exact(run.stage.game()), exact(stage.game()));
        assert_eq!(run.stage.cursor(), stage.cursor());
        fs::remove_dir_all(folder).unwrap();
    }
}
