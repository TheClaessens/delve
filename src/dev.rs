// Development tools. Debug builds only, so none of this ships.
mod scenario;

use super::*;
use scenario::Scenario;
use std::io::{Write, stdin, stdout};

const USAGE: &str = "\
./dev                    choose a scenario from a list and play it
./dev play [scenario]    play a scenario, or a fresh game
./dev list               list the scenarios
./dev check              run every check that a pull request must pass";

type Outcome = Result<(), String>;

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match args[..] {
        [] | ["play"] => {
            windowed(Game::new()).run();
            Ok(())
        }
        ["play", name] => Scenario::load(name).and_then(play),
        ["list"] => list().map(|_| ()),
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
    println!("{}\n\n{}", scenario.name, scenario.note);
    windowed(game).run();
    Ok(())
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
            windowed(Game::new()).run();
            Ok(())
        }
        Ok(i) if i <= scenarios.len() => play(scenarios.swap_remove(i - 1)),
        _ => Err("No scenario has that number.".into()),
    }
}
