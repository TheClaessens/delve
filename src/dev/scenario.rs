// A scenario is a text file in playtests/ that describes a starting situation.
// playtests/README.md documents the format.
use super::*;
use simulation::{Patch, REGROW, STARVING};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub struct Scenario {
    pub name: String,
    pub path: PathBuf,
    // The comment at the top of the file: what the scenario is for and what to look at.
    pub note: String,
    // The text above the script.
    pub source: String,
    setup: Vec<Line>,
    // What ./dev test and ./dev snap do. Playing by hand ignores it.
    pub script: Vec<Line>,
}

// Keeps its line number for error messages.
pub struct Line {
    number: usize,
    pub text: String,
}

impl Line {
    pub fn fail(&self, problem: impl std::fmt::Display) -> String {
        format!("line {}, `{}`: {problem}", self.number, self.text)
    }
}

// The repository, found the same way as the assets.
pub fn root() -> PathBuf {
    let root = std::env::var_os("BEVY_ASSET_ROOT").or(std::env::var_os("CARGO_MANIFEST_DIR"));
    PathBuf::from(root.unwrap_or_default())
}

fn folder() -> PathBuf {
    root().join("playtests")
}

pub fn point(text: &str) -> Result<Point, String> {
    text.split_once(',')
        .and_then(|(x, y)| Some(Point(x.parse().ok()?, y.parse().ok()?)))
        .filter(|p| p.0.is_finite() && p.1.is_finite())
        .ok_or(format!("`{text}` is not a position such as 3,-2"))
}

pub fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("`{text}` is not a valid number here"))
}

pub fn item(text: &str) -> Result<Item, String> {
    Ok(match text {
        "feeder" => Item::Feeder,
        "mill" => Item::Mill,
        "axe" => Item::Axe,
        "wood" => Item::Wood,
        "planks" => Item::Planks,
        "stove" => Item::Stove,
        "mushroom" => Item::Mushroom,
        "stew" => Item::Stew,
        _ => return Err(format!("`{text}` is not an item")),
    })
}

fn grid(text: &str) -> Result<(i32, i32), String> {
    let p = point(text)?;
    if p.0.fract() != 0. || p.1.fract() != 0. || p.0.abs().max(p.1.abs()) > EDGE as f32 {
        return Err(format!("`{text}` is not a tile on the map"));
    }
    Ok((p.0 as i32, p.1 as i32))
}

// Joins the corners of a belt with straight runs of tiles.
fn trace(corners: &[Point]) -> Result<Route, String> {
    let mut path = vec![corners[0]];
    for &goal in &corners[1..] {
        let mut at = *path.last().unwrap();
        if at.0 != goal.0 && at.1 != goal.1 {
            return Err(format!(
                "{},{} and {},{} are not in a straight line, so the belt needs a corner between them",
                at.0, at.1, goal.0, goal.1
            ));
        }
        while at != goal {
            let step = |from: f32, to: f32| {
                if from == to { 0. } else { (to - from).signum() }
            };
            at = Point(at.0 + step(at.0, goal.0), at.1 + step(at.1, goal.1));
            path.push(at);
        }
    }
    Ok(Route(path))
}

impl Scenario {
    pub fn path(name: &str) -> PathBuf {
        folder().join(format!("{name}.txt"))
    }

    pub fn load(name: &str) -> Result<Self, String> {
        // A recording is given as a path.
        if name.ends_with(".txt") {
            return Self::read(Path::new(name));
        }
        Self::read(&Self::path(name))
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let text = fs::read_to_string(path)
            .map_err(|_| format!("There is no scenario `{name}`. Run ./dev list to see them."))?;
        // A game that is still being played may have written half of its last frame.
        let whole = match text.rsplit_once('\n') {
            Some((whole, rest)) if rest.starts_with("frame") => whole,
            _ => &text,
        };
        Ok(Self {
            path: path.into(),
            ..Self::parse(&name, whole)
        })
    }

    pub fn all() -> Result<Vec<Self>, String> {
        let folder = folder();
        let fail = |e| format!("{}: {e}", folder.display());
        let mut names = vec![];
        for entry in fs::read_dir(&folder).map_err(fail)? {
            let path = entry.map_err(fail)?.path();
            if path.extension().is_some_and(|e| e == "txt")
                && let Some(name) = path.file_stem().and_then(|n| n.to_str())
            {
                names.push(name.to_string());
            }
        }
        names.sort();
        names.iter().map(|name| Self::load(name)).collect()
    }

    pub fn parse(name: &str, text: &str) -> Self {
        let note: Vec<&str> = text
            .lines()
            .map_while(|l| l.strip_prefix('#'))
            .map(str::trim)
            .collect();
        let source: Vec<&str> = text.lines().take_while(|l| l.trim() != "---").collect();
        let mut lines: Vec<Line> = text
            .lines()
            .enumerate()
            .map(|(i, l)| Line {
                number: i + 1,
                text: l.split('#').next().unwrap().trim().to_string(),
            })
            .filter(|l| !l.text.is_empty())
            .collect();
        let end = lines.iter().position(|l| l.text == "---");
        let script = end.map_or(vec![], |i| lines.split_off(i).split_off(1));
        Self {
            name: name.into(),
            path: default(),
            note: note.join("\n"),
            source: source.join("\n"),
            setup: lines,
            script,
        }
    }

    pub fn build(&self) -> Result<Game, String> {
        let mut game = Game::new();
        for line in &self.setup {
            apply(&mut game, &line.text)
                .map_err(|problem| format!("{}.txt {}", self.name, line.fail(problem)))?;
        }
        // What the setup did is not news to the player.
        game.events.clear();
        if !game.clear(game.player) {
            return Err(format!(
                "{}.txt: the player starts inside something solid",
                self.name
            ));
        }
        Ok(game)
    }
}

fn apply(game: &mut Game, line: &str) -> Result<(), String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words[..] {
        ["empty"] => {
            *game = Game {
                player: game.player,
                ..default()
            }
        }
        ["player", at] => {
            let p = point(at)?;
            if p.0.abs().max(p.1.abs()) > EDGE as f32 {
                return Err("this is outside the map".into());
            }
            game.player = p;
        }
        [machine @ ("feeder" | "mill" | "stove"), at] => {
            let (x, y) = grid(at)?;
            let machine = match machine {
                "feeder" => Target::Feeder,
                "mill" => Target::Mill,
                _ => Target::Stove,
            };
            if !game.place(machine, Point(x as f32, y as f32)) {
                return Err("something is in the way here".into());
            }
        }
        ["belt", ref corners @ ..] => {
            let [feeder, mill] = game
                .endpoints()
                .ok_or("place the feeder and the mill first")?;
            let mut path = vec![feeder];
            for corner in corners {
                path.push(point(corner)?);
            }
            path.push(mill);
            if !game.connect(trace(&path)?) {
                return Err("something is in the way of this belt".into());
            }
        }
        ["give", what] => game.hotbar.add(item(what)?, 1),
        ["give", what, count] => game.hotbar.add(item(what)?, number(count)?),
        ["hold", what] => {
            let what = item(what)?;
            let slots = &game.hotbar.slots;
            let slot = slots
                .iter()
                .position(|s| s.is_some_and(|s| s.item == what))
                .ok_or("the hotbar does not have this item")?;
            game.hotbar.equip(slot);
        }
        ["drop", what, at] => {
            let (x, y) = grid(at)?;
            let at = Point(x as f32, y as f32);
            if !game.allows_belt(at) {
                return Err("something is in the way here".into());
            }
            game.drop(item(what)?, at);
        }
        ["tree", ref tiles @ ..] => {
            for tile in tiles {
                let (x, y) = grid(tile)?;
                if !game.allows_belt(Point(x as f32, y as f32)) {
                    return Err(format!("something is in the way at {tile}"));
                }
                game.plant(x, y);
            }
        }
        ["mushrooms", ref tiles @ ..] => {
            for tile in tiles {
                let (x, y) = grid(tile)?;
                let at = Point(x as f32, y as f32);
                if !game.allows_belt(at) {
                    return Err(format!("something is in the way at {tile}"));
                }
                game.patches.push(Patch { at, cooldown: 0. });
            }
        }
        ["hunger", amount] => {
            let hunger: f32 = number(amount)?;
            if !(0. ..=STARVING).contains(&hunger) {
                return Err("choose between 0 and 100".into());
            }
            game.hunger = hunger;
        }
        ["fell", ref tiles @ ..] => {
            for tile in tiles {
                let at = point(tile)?;
                let tree = game.trees.iter_mut().find(|t| t.at == at);
                let tree = tree.ok_or(format!("no tree grows at {tile}"))?;
                (tree.cooldown, tree.hits) = (REGROW, 0);
            }
        }
        ["clear", a, b] => {
            let (a, b) = (point(a)?, point(b)?);
            let inside = |p: Point| {
                (a.0.min(b.0)..=a.0.max(b.0)).contains(&p.0)
                    && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1)
            };
            game.trees.retain(|t| !inside(t.at));
            game.drops.retain(|l| !inside(l.at));
            game.patches.retain(|p| !inside(p.at));
        }
        ["load", logs] => game.line.stored += number::<u32>(logs)?,
        ["run", seconds] => {
            let seconds: f32 = number(seconds)?;
            if !(0. ..=600.).contains(&seconds) {
                return Err("choose between 0 and 600 seconds".into());
            }
            for _ in 0..(seconds * 64.).round() as u32 {
                game.update(1. / 64., Point::default());
            }
        }
        _ => return Err("this is not a setup command. See playtests/README.md".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(text: &str) -> Result<Game, String> {
        Scenario::parse("test", text).build()
    }

    #[test]
    fn every_scenario_builds_and_says_what_it_is_for() {
        let scenarios = Scenario::all().unwrap();
        assert!(!scenarios.is_empty());
        for s in scenarios {
            s.build().unwrap();
            assert!(!s.note.is_empty(), "{}", s.name);
        }
    }

    #[test]
    fn a_scenario_describes_a_running_line() {
        let game = build(
            "# A note.\nempty\nplayer 0,-3\nfeeder -3,0 # comment\nmill 3,2\n\
             belt 0,0 0,2\ngive wood 4\nhold wood\nload 30\nrun 20\n",
        )
        .unwrap();
        assert_eq!(game.line.route, simulation::test_line().route);
        assert_eq!(game.hotbar.held(), Some(Item::Wood));
        assert!(game.trees.is_empty() && game.line.ready > 0 && game.line.stored > 0);
    }

    #[test]
    fn a_recording_still_being_written_loses_only_its_unfinished_frame() {
        let path = std::env::temp_dir().join(format!("delve-half-{}.txt", std::process::id()));
        for (text, frames) in [
            ("---\nframe 8 +E\nframe 83", 1),
            ("---\nframe 8\nframe 83\n", 2),
        ] {
            fs::write(&path, text).unwrap();
            assert_eq!(Scenario::read(&path).unwrap().script.len(), frames);
        }
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn mistakes_name_their_line() {
        for (text, expected) in [
            ("# Note\n\nfly 3", "line 3, `fly 3`: this is not a setup"),
            ("player 3", "`3` is not a position"),
            ("player 2000,0", "outside the map"),
            ("feeder 5,2", "something is in the way"),
            ("empty\nbelt 0,0", "place the feeder and the mill first"),
            (
                "empty\nfeeder -3,0\nmill 3,2\nbelt",
                "needs a corner between",
            ),
            ("hold wood", "does not have this item"),
            ("fell 0,0", "no tree grows at 0,0"),
            ("player 5,2", "inside something solid"),
            ("run -1", "between 0 and 600"),
        ] {
            let error = build(text).err().unwrap();
            assert!(error.contains(expected), "{error}");
        }
    }
}
