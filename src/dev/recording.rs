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
    folder: PathBuf,
    // Written without a buffer, so the file is complete after a crash.
    file: Option<File>,
    cursor: Option<Vec2>,
    size: Vec2,
    focused: bool,
}

pub fn install(app: &mut App, folder: &Path) {
    app.insert_resource(Recorder {
        folder: folder.into(),
        file: None,
        cursor: None,
        size: Vec2::ZERO,
        focused: true,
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
    use crate::hotbar::SLOTS;

    fn exact(g: &Game) -> String {
        let trees: f32 = g.trees.iter().map(|t| t.cooldown).sum();
        let (x, y) = (g.player.0.to_bits(), g.player.1.to_bits());
        let line = (&g.line.logs, g.line.elapsed, g.line.belt_travel());
        format!("{x} {y} {trees} {line:?} {}", script::describe(g))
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
        let tree = stage.screen(Point(1., -2.)).unwrap();
        let left = MouseButton::Left;
        let (w, a) = (KeyCode::KeyW, KeyCode::KeyA);
        // The first and the last slot in a window of 900 by 600.
        let slots = [246., 654.].map(|x| Input::Cursor(Some(Vec2::new(x, 558.))));
        let script: Vec<(usize, Vec<Input>)> = vec![
            (3, vec![]),
            (1, vec![Input::Cursor(Some(tree))]),
            (
                1,
                vec![Input::Button(left, true), Input::Button(left, false)],
            ),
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
        assert!(stage.game().hotbar.slots[SLOTS - 1].is_some());
        assert!(script::describe(stage.game()).contains("1 wood"));
        stage.frame(Duration::ZERO, vec![Input::Key(KeyCode::KeyB, true)]);

        let recording = Scenario::read(&folder.join("report-1.txt")).unwrap();
        let mut run = Run::new(&recording, None).unwrap();
        run.play(&recording).unwrap();
        assert_eq!(exact(run.stage.game()), exact(stage.game()));
        // The last pinch has not settled, so this also compares a size between levels.
        assert_eq!(run.stage.zoom().to_bits(), stage.zoom().to_bits());
        fs::remove_dir_all(folder).unwrap();
    }
}
