// Development tools. Debug builds only, so none of this ships.
mod film;
pub mod input;
mod live;
#[cfg(feature = "dev")]
mod performance;
mod recording;
#[cfg(feature = "dev")]
mod remote;
pub mod scenario;
pub mod script;
pub mod stage;

use super::*;
use scenario::Scenario;
use script::Run;
use std::io::{Write, stdin, stdout};
use std::path::PathBuf;

const USAGE: &str = "\
./dev                    choose a scenario from a list and play it
./dev play [scenario] [remote]
                         play a scenario, or a fresh game; with remote, ./dev ask can read it
./dev ask                print the state of the game started with remote
./dev ask <method> [params]
                         send it any other Bevy Remote Protocol request
./dev list               list the scenarios
./dev test [scenario]    play the scripts without a window and check them
./dev snap <scenario>    play one script and save its pictures in captures/
./dev trace <scenario> [at <second> ...]
                         play one script and print what changed and when, with pictures
                         at the given seconds
./dev video <scenario> [gif]
                         film one script, with an overview picture next to the video
./dev video <recording.txt> [gif] last <seconds>
                         film the end of a recording

A recording from captures/ works in place of a scenario everywhere.

./dev check              run the format, lint and test checks";

type Outcome = Result<(), String>;

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match args[..] {
        // `./run.command` is the game as a player gets it.
        [] | ["new"] => {
            player(!args.is_empty());
            Ok(())
        }
        ["play"] => {
            start(Game::new(), None, false);
            Ok(())
        }
        ["play", "remote"] => {
            start(Game::new(), None, true);
            Ok(())
        }
        ["play", name] => Scenario::load(name).and_then(|s| play(s, false)),
        ["play", name, "remote"] => Scenario::load(name).and_then(|s| play(s, true)),
        #[cfg(feature = "dev")]
        ["ask", ref words @ ..] => {
            remote::ask(bevy::remote::http::DEFAULT_PORT, words).map(|a| println!("{a}"))
        }
        ["list"] => list().map(|_| ()),
        ["test"] => Scenario::all().and_then(test),
        ["test", name] => Scenario::load(name).and_then(|s| test(vec![s])),
        ["snap", name] => Scenario::load(name).and_then(snap),
        ["trace", name, ref options @ ..] => Scenario::load(name).and_then(|s| trace(s, options)),
        ["video", name, ref options @ ..] => Scenario::load(name).and_then(|s| video(s, options)),
        ["menu"] => menu(),
        _ => Err(USAGE.into()),
    };
    if let Err(message) = outcome {
        eprintln!("{message}");
        std::process::exit(1);
    }
}

fn play(scenario: Scenario, remote: bool) -> Outcome {
    let game = scenario.build()?;
    println!("{}\n\n{}\n", scenario.name, scenario.note);
    start(game, Some(scenario.path), remote);
    Ok(())
}

// A window with the live controls.
#[cfg_attr(not(feature = "dev"), allow(unused_variables))]
fn start(game: Game, scenario: Option<PathBuf>, remote: bool) {
    println!("{}", live::KEYS);
    let mut app = windowed(game);
    #[cfg(feature = "dev")]
    app.add_plugins(performance::PerformancePlugin);
    #[cfg(feature = "dev")]
    if remote {
        app.add_plugins(remote::RemoteInspectionPlugin::default());
    }
    live::install(&mut app, scenario, &scenario::root().join("captures"));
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

fn video(scenario: Scenario, options: &[&str]) -> Outcome {
    let (kind, options) = match options {
        ["gif", rest @ ..] => ("gif", rest),
        rest => ("mp4", rest),
    };
    let last = match options {
        [] => None,
        ["last", seconds] => Some(scenario::number(seconds)?),
        _ => return Err(USAGE.into()),
    };
    let folder = folder(&scenario);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = folder.join(format!("video.{kind}"));
    Run::new(&scenario, Some(folder))?.film(&scenario, &file, last)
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

fn trace(scenario: Scenario, options: &[&str]) -> Outcome {
    let pictures: Vec<f32> = match options {
        [] => vec![],
        ["at", seconds @ ..] => seconds
            .iter()
            .map(|s| scenario::number(s))
            .collect::<Result<_, _>>()?,
        _ => return Err(USAGE.into()),
    };
    let folder = (!pictures.is_empty()).then(|| folder(&scenario));
    let mut run = Run::new(&scenario, folder)?;
    let outcome = run.trace(&scenario, pictures);
    for path in &run.saved {
        println!("{}", path.display());
    }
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
            start(Game::new(), None, false);
            Ok(())
        }
        Ok(i) if i <= scenarios.len() => play(scenarios.swap_remove(i - 1), false),
        _ => Err("No scenario has that number.".into()),
    }
}
