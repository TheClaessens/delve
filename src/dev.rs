// Development tools. Debug builds only, so none of this ships.
mod film;
mod input;
mod live;
mod scenario;
mod script;
mod stage;

use super::*;
use scenario::Scenario;
use script::Run;
use std::io::{Write, stdin, stdout};
use std::path::PathBuf;

const USAGE: &str = "\
./dev                    choose a scenario from a list and play it
./dev play [scenario]    play a scenario, or a fresh game
./dev list               list the scenarios
./dev test [scenario]    play the scripts without a window and check them
./dev snap <scenario>    play one script and save its pictures in captures/
./dev video <scenario> [gif]
                         film one script, with an overview picture next to the video
./dev check              run every check that a pull request must pass";

type Outcome = Result<(), String>;

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match args[..] {
        // `./run.command` is the game as a player gets it.
        [] => {
            windowed(Game::new()).run();
            Ok(())
        }
        ["play"] => {
            start(Game::new(), None);
            Ok(())
        }
        ["play", name] => Scenario::load(name).and_then(play),
        ["list"] => list().map(|_| ()),
        ["test"] => Scenario::all().and_then(test),
        ["test", name] => Scenario::load(name).and_then(|s| test(vec![s])),
        ["snap", name] => Scenario::load(name).and_then(snap),
        ["video", name] => Scenario::load(name).and_then(|s| video(s, "mp4")),
        ["video", name, "gif"] => Scenario::load(name).and_then(|s| video(s, "gif")),
        ["menu"] => menu(),
        _ => Err(USAGE.into()),
    };
    if let Err(message) = outcome {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn play(scenario: Scenario) -> Outcome {
    let game = scenario.build()?;
    println!("{}\n\n{}\n", scenario.name, scenario.note);
    start(game, Some(Scenario::path(&scenario.name)));
    Ok(())
}

// A window with the live controls.
fn start(game: Game, scenario: Option<PathBuf>) {
    println!("{}", live::KEYS);
    let mut app = windowed(game);
    live::install(&mut app, scenario);
    app.run();
}

fn test(scenarios: Vec<Scenario>) -> Outcome {
    let mut failed = 0;
    for (scenario, outcome) in scenarios.iter().zip(script::play_all(&scenarios)) {
        match outcome {
            Ok(()) => println!("ok      {}", scenario.name),
            Err(problem) => {
                failed += 1;
                println!("FAILED  {problem}");
            }
        }
    }
    match failed {
        0 => Ok(()),
        n => Err(format!("{n} failed")),
    }
}

fn folder(scenario: &Scenario) -> PathBuf {
    scenario::root().join("captures").join(&scenario.name)
}

fn video(scenario: Scenario, kind: &str) -> Outcome {
    let folder = folder(&scenario);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Run::new(&scenario, Some(folder.clone()))?
        .film(&scenario, &folder.join(format!("video.{kind}")))
}

fn snap(scenario: Scenario) -> Outcome {
    let mut run = Run::new(&scenario, Some(folder(&scenario)))?;
    run.snap("start")?;
    // The picture of a failure is often the most useful one.
    let outcome = run.play(&scenario);
    run.snap("end")?;
    for path in &run.saved {
        println!("{}", path.display());
    }
    println!("{}", script::describe(run.stage.game()));
    outcome
}

fn list() -> Result<Vec<Scenario>, String> {
    let scenarios = Scenario::all()?;
    for (i, s) in scenarios.iter().enumerate() {
        let summary = s.note.lines().next().unwrap_or_default();
        println!("{:3}  {:20} {summary}", i + 1, s.name);
    }
    Ok(scenarios)
}

fn menu() -> Outcome {
    println!("  0  {:20} A new game from the start.", "fresh");
    let mut scenarios = list()?;
    print!("\nNumber: ");
    stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    stdin().read_line(&mut line).map_err(|e| e.to_string())?;
    match line.trim().parse::<usize>() {
        Ok(0) => {
            start(Game::new(), None);
            Ok(())
        }
        Ok(i) if i <= scenarios.len() => play(scenarios.swap_remove(i - 1)),
        _ => Err("No scenario has that number.".into()),
    }
}
