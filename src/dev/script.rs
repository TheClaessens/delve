// Plays the steps below the `---` line of a scenario. playtests/README.md documents them.
use super::film::Film;
use super::input::{Input, key};
use super::scenario::{Line, item, number, point};
use super::stage::{FRAME, Stage};
use super::*;
use bevy::input::mouse::MouseScrollUnit;
use pause::{Control, GameState, ScreenSettings};
use sound::Volume;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;
use std::{
    fs,
    path::{Path, PathBuf},
};

// Logical pixels per frame, slow enough to follow and to cross every tile on the way.
const CURSOR_SPEED: f32 = 24.;
// Each run also uses the engine's own threads, so this stays well below the number of cores.
const WORKERS: usize = 4;
const PATIENCE: u32 = 120 * 60;
const MOVES: [KeyCode; 4] = [KeyCode::KeyA, KeyCode::KeyD, KeyCode::KeyS, KeyCode::KeyW];

pub struct Run {
    pub stage: Stage,
    // Where snapshots go. Without it, `snap` does nothing.
    folder: Option<PathBuf>,
    pub saved: Vec<PathBuf>,
    film: Option<Film>,
    trace: Option<Trace>,
}

// Prints each change in the game with its time, and takes pictures at some of those times.
struct Trace {
    time: Duration,
    last: String,
    pictures: Vec<f32>,
}

#[derive(Clone, Copy)]
enum Spot {
    Tile(Point),
    Slot(usize),
    // A control of the pause panel, and a value on its slider.
    Panel(Control, f32),
}

fn spot(text: &str) -> Result<Spot, String> {
    match text.strip_prefix("slot:") {
        Some(slot) => match number(slot)? {
            n @ 1..=hotbar::SLOTS => Ok(Spot::Slot(n - 1)),
            _ => Err(format!("the hotbar has no slot {slot}")),
        },
        None => Ok(match text {
            "play" => Spot::Panel(Control::Play, 0.),
            "mute" => Spot::Panel(Control::Mute, 0.),
            "fullscreen" => Spot::Panel(Control::Fullscreen, 0.),
            _ => match text.strip_prefix("volume:") {
                Some(level) => Spot::Panel(Control::Volume, number(level)?),
                None => Spot::Tile(point(text)?),
            },
        }),
    }
}

// A key by name, or a zoom key by the character it types.
fn press(name: &str, down: bool) -> Result<Input, String> {
    match zoom::CHARACTERS.iter().find(|c| name == c.0.to_string()) {
        Some(&(c, _)) => Ok(Input::Typed(c, down)),
        None => Ok(Input::Key(key(name)?, down)),
    }
}

// Plays every script without pictures, a few at a time.
pub fn play_all(scenarios: &[Scenario]) -> Vec<Outcome> {
    let next = AtomicUsize::new(0);
    let outcomes = Mutex::new(vec![Ok(()); scenarios.len()]);
    std::thread::scope(|threads| {
        for _ in 0..WORKERS.min(scenarios.len()) {
            threads.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(scenario) = scenarios.get(i) else {
                        break;
                    };
                    let outcome = Run::new(scenario, None).and_then(|mut run| run.play(scenario));
                    outcomes.lock().unwrap()[i] = outcome;
                }
            });
        }
    });
    outcomes.into_inner().unwrap()
}

// One line with everything a script can check.
pub fn describe(g: &Game) -> String {
    let Point(x, y) = g.player;
    format!(
        "player {x:.2},{y:.2}; hunger {:.0}; {}",
        g.hunger,
        belongings(g)
    )
}

// The part that changes only when something happens.
fn belongings(g: &Game) -> String {
    let at =
        |p: Option<Point>| p.map_or("nowhere".into(), |p| format!("{},{}", p.0 + 0., p.1 + 0.));
    let bar = g.hotbar.slots.iter().flatten();
    let bar: Vec<String> = bar
        .map(|s| format!("{} {:?}", s.count, s.item).to_lowercase())
        .collect();
    format!(
        "hotbar {}; holding {}; feeder at {}, stored {}; mill at {}, ready {}; belt {}, logs {}; stove at {}, wood {}, mushrooms {}, cooking {}, cooked {}; loot {}",
        bar.join(", "),
        g.hotbar
            .held()
            .map_or("nothing".into(), |i| format!("{i:?}").to_lowercase()),
        at(g.machines[0]),
        g.line.stored,
        at(g.machines[1]),
        g.line.ready,
        g.line.route.len(),
        g.line.logs.len(),
        at(g.stove.at),
        g.stove.wood,
        g.stove.mushrooms,
        g.stove.cooking,
        g.stove.ready,
        g.drops.len(),
    )
}

fn holds(world: &World, words: &[&str]) -> Result<bool, String> {
    let g = &world.resource::<Session>().0;
    let paused = *world.resource::<State<GameState>>().get() == GameState::Paused;
    let volume = world.resource::<Volume>();
    let full = world.resource::<ScreenSettings>().fullscreen;
    let machine = |name: &str| match name {
        "feeder" => g.machines[0],
        "mill" => g.machines[1],
        _ => g.stove.at,
    };
    Ok(match *words {
        ["paused"] => paused,
        ["running"] => !paused,
        ["volume", level] => (volume.level - number::<f32>(level)?).abs() < 0.02,
        ["muted"] => volume.muted,
        ["unmuted"] => !volume.muted,
        ["fullscreen"] => full,
        ["windowed"] => !full,
        ["holding", "nothing"] => g.hotbar.held().is_none(),
        ["holding", what] => g.hotbar.held() == Some(item(what)?),
        ["stored", n] => g.line.stored == number::<u32>(n)?,
        ["ready", n] => g.line.ready == number::<u32>(n)?,
        ["hunger", n] => (g.hunger - number::<f32>(n)?).abs() < 1.,
        ["cooking"] => g.stove.cooking,
        ["cold"] => !g.stove.cooking,
        ["stove", "wood", n] => g.stove.wood == number::<u32>(n)?,
        ["stove", "mushroom", n] => g.stove.mushrooms == number::<u32>(n)?,
        ["cooked", n] => g.stove.ready == number::<u32>(n)?,
        ["loot", n] => g.drops.len() == number::<usize>(n)?,
        ["belt", n] => g.line.route.len() == number::<usize>(n)?,
        ["logs", n] => g.line.logs.len() == number::<usize>(n)?,
        ["player", at] => {
            let at = point(at)?;
            (at.0 - g.player.0).abs() < 0.1 && (at.1 - g.player.1).abs() < 0.1
        }
        [name @ ("feeder" | "mill" | "stove"), "at", "nowhere"] => machine(name).is_none(),
        [name @ ("feeder" | "mill" | "stove"), "at", at] => machine(name) == Some(point(at)?),
        ["tree", at, state @ ("standing" | "felled")] => {
            let at = point(at)?;
            let tree = g.trees.iter().find(|t| t.at == at);
            let tree = tree.ok_or("no tree grows here")?;
            (tree.cooldown == 0.) == (state == "standing")
        }
        ["mushrooms", at, state @ ("grown" | "picked")] => {
            let at = point(at)?;
            let patch = g.patches.iter().find(|p| p.at == at);
            let patch = patch.ok_or("no mushrooms grow here")?;
            (patch.cooldown == 0.) == (state == "grown")
        }
        [what, n] => {
            let what = item(what)?;
            let stacks = g.hotbar.slots.iter().flatten();
            let count: u32 = stacks.filter(|s| s.item == what).map(|s| s.count).sum();
            count == number::<u32>(n)?
        }
        _ => return Err("this is not something a script can check".into()),
    })
}

impl Run {
    pub fn new(scenario: &Scenario, folder: Option<PathBuf>) -> Result<Self, String> {
        Ok(Self {
            stage: Stage::new(scenario.build()?, folder.is_some())?,
            folder,
            saved: vec![],
            film: None,
            trace: None,
        })
    }

    pub fn play(&mut self, scenario: &Scenario) -> Outcome {
        self.steps(scenario, &scenario.script)
    }

    fn steps(&mut self, scenario: &Scenario, lines: &[Line]) -> Outcome {
        for line in lines {
            self.step(&line.text).map_err(|problem| {
                let state = describe(self.stage.game());
                format!("{}.txt {}\n  {state}", scenario.name, line.fail(problem))
            })?;
        }
        Ok(())
    }

    fn frame(&mut self, input: Vec<Input>) {
        self.timed_frame(FRAME, input);
    }

    fn timed_frame(&mut self, time: Duration, input: Vec<Input>) {
        if let Some(film) = &mut self.film {
            film.roll(&mut self.stage, time);
        }
        self.stage.frame(time, input);
        if let Some(film) = &mut self.film
            && let Err(problem) = film.develop(&mut self.stage, 8)
        {
            // Let the script finish. Its outcome matters more than the video.
            eprintln!("{problem}");
            self.film = None;
        }
        self.note_changes(time);
    }

    fn note_changes(&mut self, frame: Duration) {
        let Some(trace) = &mut self.trace else { return };
        trace.time += frame;
        let time = trace.time.as_secs_f32();
        let game = self.stage.game();
        let state = belongings(game);
        if state != trace.last {
            let Point(x, y) = game.player;
            println!("{time:7.2}  at {x:.1},{y:.1}; {state}");
            trace.last = state;
        }
        let due = |at: &mut f32| *at <= time;
        let due: Vec<f32> = trace.pictures.extract_if(.., due).collect();
        for at in due {
            if let Err(problem) = self.snap(&format!("at-{at}").replace('.', "-")) {
                eprintln!("{problem}");
            }
        }
    }

    // Plays the script and tells what changed and when.
    pub fn trace(&mut self, scenario: &Scenario, pictures: Vec<f32>) -> Outcome {
        self.trace = Some(Trace {
            time: Duration::ZERO,
            last: String::new(),
            pictures,
        });
        self.play(scenario)
    }

    // Films the whole script or the last seconds of a recording, and also what led to a failure.
    pub fn film(&mut self, scenario: &Scenario, video: &Path, last: Option<f32>) -> Outcome {
        let film = Some(Film::new(video));
        let outcome = if let Some(last) = last {
            let mut left = Duration::from_secs_f32(last.clamp(0.1, 3600.));
            let mut start = scenario.script.len();
            for line in scenario.script.iter().rev() {
                let words: Vec<&str> = line.text.split_whitespace().collect();
                let ["frame", inputs @ ..] = &words[..] else {
                    return Err("`last` works only with a recording".into());
                };
                start -= 1;
                let time = recording::frame(inputs).map_err(|e| line.fail(e))?.0;
                left = left.saturating_sub(time);
                if left.is_zero() {
                    break;
                }
            }
            let (before, filmed) = scenario.script.split_at(start);
            self.steps(scenario, before)?;
            self.film = film;
            self.steps(scenario, filmed)
        } else {
            self.film = film;
            self.play(scenario)
        };
        self.wait(0.5);
        let film = self.film.take().ok_or("The video is incomplete.")?;
        let overview = video.with_extension("png");
        let seconds = film.finish(&mut self.stage, &overview)?;
        println!("{}", video.display());
        println!(
            "{} (one picture every {seconds:.2} s of video)",
            overview.display()
        );
        outcome
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / FRAME.as_secs_f32()).round() as u32 {
            self.frame(vec![]);
        }
    }

    fn aim(&mut self, spot: Spot) -> Result<Vec2, String> {
        match spot {
            Spot::Tile(at) => self.stage.screen(at),
            Spot::Slot(i) => Ok(self.stage.slot(i)),
            Spot::Panel(control, along) => self.stage.control(control, along),
        }
    }

    fn glide(&mut self, spot: Spot) -> Outcome {
        loop {
            // The camera may still be moving.
            let goal = self.aim(spot)?;
            let size = self.stage.size();
            if !Rect::from_corners(Vec2::ZERO, size).contains(goal) {
                return Err("this is outside the window".into());
            }
            let from = self.stage.cursor().unwrap_or(size / 2.);
            let next = from.move_towards(goal, CURSOR_SPEED);
            self.frame(vec![Input::Cursor(Some(next))]);
            if next == goal {
                return Ok(());
            }
        }
    }

    fn click(&mut self, button: MouseButton, spots: &[&str]) -> Outcome {
        for (i, text) in spots.iter().enumerate() {
            self.glide(spot(text)?)?;
            if i == 0 {
                self.frame(vec![Input::Button(button, true)]);
            }
        }
        if spots.is_empty() {
            self.frame(vec![Input::Button(button, true)]);
        }
        self.wait(0.05);
        self.frame(vec![Input::Button(button, false)]);
        Ok(())
    }

    // Holds the movement keys until the player arrives. It walks straight, not around things.
    fn walk(&mut self, goal: Point) -> Outcome {
        let mut held = [false; 4];
        let mut stuck = 0;
        loop {
            let Point(x, y) = self.stage.game().player;
            let (dx, dy) = (goal.0 - x, goal.1 - y);
            let want = [dx < -0.05, dx > 0.05, dy < -0.05, dy > 0.05];
            let changes = (0..4).filter(|&i| want[i] != held[i]);
            let input = changes.map(|i| Input::Key(MOVES[i], want[i])).collect();
            held = want;
            self.frame(input);
            if want == [false; 4] {
                return Ok(());
            }
            let moved = self.stage.game().player != Point(x, y);
            stuck = if moved { 0 } else { stuck + 1 };
            if stuck == 20 {
                let release = (0..4).filter(|&i| held[i]);
                let input = release.map(|i| Input::Key(MOVES[i], false)).collect();
                self.frame(input);
                return Err("something blocks the player".into());
            }
        }
    }

    fn holds(&self, words: &[&str]) -> Result<bool, String> {
        match *words {
            ["zoom", size] => Ok((self.stage.zoom() - number::<f32>(size)?).abs() < 0.001),
            _ => holds(self.stage.world(), words),
        }
    }

    // Down, which is toward the next slot, for a positive number.
    fn scroll(&mut self, slots: i32) {
        for _ in 0..slots.abs() {
            let y = -slots.signum() as f32;
            self.frame(vec![Input::Wheel(MouseScrollUnit::Line, y)]);
        }
    }

    pub fn snap(&mut self, name: &str) -> Outcome {
        let Some(folder) = &self.folder else {
            return Ok(());
        };
        let path = folder.join(format!("{name}.png"));
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let image = self.stage.snapshot()?;
        let image = image.try_into_dynamic().map_err(|e| e.to_string())?;
        image.to_rgb8().save(&path).map_err(|e| e.to_string())?;
        self.saved.push(path);
        Ok(())
    }

    fn step(&mut self, line: &str) -> Outcome {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["wait", seconds] => {
                let seconds: f32 = number(seconds)?;
                self.wait(seconds.clamp(0., 600.));
            }
            ["press", name] => {
                self.frame(vec![press(name, true)?]);
                self.frame(vec![press(name, false)?]);
            }
            ["press", name, seconds] => {
                let seconds: f32 = number(seconds)?;
                self.frame(vec![press(name, true)?]);
                self.wait(seconds.clamp(0., 600.));
                self.frame(vec![press(name, false)?]);
            }
            ["walk", ref stops @ ..] => {
                for stop in stops {
                    self.walk(point(stop)?)?;
                }
            }
            ["point", at] => self.glide(spot(at)?)?,
            ["click"] => self.click(MouseButton::Left, &[])?,
            ["click", at] => self.click(MouseButton::Left, &[at])?,
            ["right-click"] => self.click(MouseButton::Right, &[])?,
            ["drag", _, _, ..] => self.click(MouseButton::Left, &words[1..])?,
            ["scroll", slots] => self.scroll(number(slots)?),
            ["scroll", slots, held @ ("Control" | "Command")] => {
                let slots = number(slots)?;
                self.frame(vec![press(held, true)?]);
                self.scroll(slots);
                self.frame(vec![press(held, false)?]);
            }
            ["pinch", amount] => {
                // Spread over a few frames, as fingers would.
                const FRAMES: u8 = 12;
                let amount: f32 = number(amount)?;
                for _ in 0..FRAMES {
                    self.frame(vec![Input::Pinch(amount / f32::from(FRAMES))]);
                }
            }
            ["size", size] => {
                let Point(x, y) = point(size)?;
                if !(hud::MIN_WINDOW_WIDTH..=4096.).contains(&x) || !(360. ..=4096.).contains(&y) {
                    return Err("the window cannot have this size".into());
                }
                self.frame(vec![Input::Size(Vec2::new(x, y))]);
                self.frame(vec![]);
            }
            ["expect", "cursor", shape] => {
                let shown = format!("{:?}", self.stage.cursor_icon());
                if !shown.eq_ignore_ascii_case(&shape.replace('-', "")) {
                    return Err(format!("the cursor is {shown}"));
                }
            }
            ["expect", ref state @ ..] => {
                if !self.holds(state)? {
                    return Err("this is not the case".into());
                }
            }
            ["until", ref state @ ..] => {
                let mut frames = 0;
                while !self.holds(state)? {
                    if frames == PATIENCE {
                        return Err("this did not happen within two minutes".into());
                    }
                    self.frame(vec![]);
                    frames += 1;
                }
            }
            ["speed", factor] => {
                let speed = number(factor)?;
                if !(1..=100).contains(&speed) {
                    return Err("choose between 1 and 100".into());
                }
                if let Some(film) = &mut self.film {
                    film.speed = speed;
                }
            }
            ["frame", ref inputs @ ..] => {
                let (time, inputs) = recording::frame(inputs)?;
                self.timed_frame(time, inputs);
            }
            ["log"] => println!("{}", describe(self.stage.game())),
            ["snap", name] => {
                let valid = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
                if !name.chars().all(valid) {
                    return Err("use only letters, digits and dashes in the name".into());
                }
                self.snap(name)?;
            }
            _ => return Err("this is not a script step. See playtests/README.md".into()),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Outcome {
        let scenario = Scenario::parse("test", text);
        Run::new(&scenario, None)?.play(&scenario)
    }

    #[test]
    fn every_scripted_playtest_passes() {
        let scenarios = Scenario::all().unwrap();
        let outcomes = play_all(&scenarios);
        let failures: Vec<String> = outcomes.into_iter().filter_map(Result::err).collect();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[derive(Resource, Default)]
    struct Heard(Vec<Event>);

    #[test]
    fn a_session_reports_what_happened_in_order() {
        use Event::*;
        let scenario = Scenario::load("first-session").unwrap();
        let mut run = Run::new(&scenario, None).unwrap();
        run.stage.app().init_resource::<Heard>().add_systems(
            Last,
            |mut happened: MessageReader<Happened>, mut heard: ResMut<Heard>| {
                heard.0.extend(happened.read().map(|h| h.0));
            },
        );
        run.play(&scenario).unwrap();
        let (feeder, mill) = (Point(-3., 0.), Point(3., 2.));
        // Where a pulled piece is picked up depends on the walk, and an aim comes from pixels.
        let heard = run.stage.app().world().resource::<Heard>().0.iter();
        let heard: Vec<Event> = heard
            .map(|&e| match e {
                PickedUp(_) => PickedUp(Point::default()),
                Swung(_) => Swung(Point::default()),
                e => e,
            })
            .collect();
        let (tree, anywhere) = (Point(5., -2.), Point::default());
        assert_eq!(
            heard,
            [
                PickedUp(anywhere),
                Equipped,
                Swung(anywhere),
                Chopped(tree),
                Swung(anywhere),
                Chopped(tree),
                Swung(anywhere),
                Chopped(tree),
                Felled(tree),
                PickedUp(anywhere),
                PickedUp(anywhere),
                PickedUp(anywhere),
                Equipped,
                Placed(feeder),
                Equipped,
                Placed(mill),
                Connected(mill),
                Loaded(feeder),
                Collected(mill),
            ]
        );
    }

    #[test]
    fn failures_name_the_step_and_the_state() {
        for (script, expected) in [
            ("expect wood 1", "line 3, `expect wood 1`: this is not"),
            ("walk 0,0 5,-2", "something blocks the player"),
            ("point 20,20", "outside the window"),
            ("click slot:10", "no slot 10"),
            ("snap ../x", "only letters"),
            ("dance", "not a script step"),
        ] {
            let error = run(&format!("player 3,-2\n---\n{script}")).unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert!(error.contains("hotbar 1 feeder, 1 mill"), "{error}");
        }
    }

    // `frame` steps give the keys a layout would: one frame, each key and what it types.
    #[test]
    fn zoom_keys_follow_the_typed_character() {
        run(
            // A French `-` is on the 6 key. It zooms and leaves the hotbar alone, and with
            // the game paused it does so at once.
            "---\npress 2\nframe 0 +6 typed:+-\nframe 0 -6 typed:--\nexpect zoom 2\n\
             expect holding mill\n\
             frame 16666667 +Shift typed:++\nframe 16666667 -Shift\nframe 16666667 typed:-=\n\
             press +\nwait 0.5\nexpect zoom 4",
        )
        .unwrap();
    }

    #[test]
    fn escape_cancels_a_drag_before_it_pauses() {
        let setup = "clear -4,-2 4,3\nplayer -3,-1\nfeeder -3,0\nmill 3,2";
        let mut run = Run::new(&Scenario::parse("test", setup), None).unwrap();
        let button = |run: &mut Run, down| run.frame(vec![Input::Button(MouseButton::Left, down)]);
        // A belt drag, then an item drag. Each first Escape only ends the drag.
        for (from, to) in [("-3,0", "0,0"), ("slot:1", "slot:5")] {
            run.step(&format!("point {from}")).unwrap();
            button(&mut run, true);
            run.step(&format!("point {to}")).unwrap();
            run.step("press Escape").unwrap();
            run.step("expect running").unwrap();
            button(&mut run, false);
            run.step("press Escape").unwrap();
            run.step("expect paused").unwrap();
            run.step("press Escape").unwrap();
            run.step("expect running").unwrap();
        }
        run.step("expect belt 0").unwrap();
        assert!(run.stage.game().hotbar.slots[4].is_none());

        // Losing the window does not pause, and neither does Escape without it.
        run.frame(vec![Input::Focus(false)]);
        run.step("press Escape").unwrap();
        run.step("expect running").unwrap();
        run.frame(vec![Input::Focus(true)]);
        run.step("press Escape").unwrap();
        run.frame(vec![Input::Focus(false)]);
        run.step("expect paused").unwrap();
    }

    #[test]
    fn keys_slots_and_scrolling_reach_the_hotbar() {
        run(
            "player 0,-2\n---\npress 2\nexpect holding mill\nscroll -1\nexpect holding feeder\n\
             right-click\nexpect holding nothing\nclick slot:2\nexpect holding mill\n\
             drag slot:2 slot:5\npress 5\nexpect holding mill\npress D 1\nexpect axe 1",
        )
        .unwrap();
    }
}
