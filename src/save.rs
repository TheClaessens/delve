// The factory survives closing the game. Reflection writes and reads the rules' own types,
// so a new field is saved without changes here. Raise the number in HEADER when an old
// save would mean something else.
use super::{Game, Session};
use bevy::prelude::*;
use bevy::reflect::{
    TypeRegistry,
    serde::{TypedReflectDeserializer, TypedReflectSerializer},
};
use bevy::window::WindowFocused;
use std::any::TypeId;
use std::env::{self, home_dir};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};

const NAME: &str = "save.ron";
const HEADER: &str = "// Delve save 2";
const EVERY: f32 = 30.;

pub struct SavePlugin {
    // Without a folder, nothing is read or written.
    pub folder: Option<PathBuf>,
    pub new: bool,
}

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let Some(folder) = &self.folder else {
            warn!("Found no folder for the save, so this game is not kept.");
            return;
        };
        let (game, file) = open(folder, self.new);
        app.insert_resource(Session(game, file))
            .add_systems(Last, autosave);
    }
}

// The platform's folder for application data.
pub fn folder() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        // The local application data folder, despite the name.
        bevy::platform::dirs::preferences_dir()
    } else if cfg!(target_os = "macos") {
        home_dir().map(|home| home.join("Library/Application Support"))
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| home_dir().map(|home| home.join(".local/share")))
    };
    base.map(|base| base.join("Delve"))
}

// Files are written on their own thread, one after the other, so a slow disk never holds
// up a frame. Dropping this waits for the last one.
pub struct SaveFile {
    queue: Option<Sender<String>>,
    writer: Option<JoinHandle<()>>,
    // Counts time played, so it stands still while the game is paused.
    timer: Timer,
}

impl SaveFile {
    fn new(folder: PathBuf) -> Self {
        let (queue, texts) = channel::<String>();
        let writer = thread::spawn(move || {
            for text in texts {
                if let Err(problem) = replace(&folder, &text) {
                    error!("Could not save: {problem}");
                }
            }
        });
        Self {
            queue: Some(queue),
            writer: Some(writer),
            timer: Timer::from_seconds(EVERY, TimerMode::Repeating),
        }
    }

    fn write(&self, game: &Game) {
        match encode(game) {
            Ok(text) => {
                if let Some(queue) = &self.queue {
                    // Fails only if the writer is gone, and it has said why.
                    let _ = queue.send(text);
                }
            }
            Err(problem) => error!("Could not save: {problem}"),
        }
    }
}

impl Drop for SaveFile {
    fn drop(&mut self) {
        // The writer stops once the queue is closed and empty.
        self.queue = None;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

// Every way out of the game drops the session. A message would not do: Cmd+Q on macOS
// sends no `AppExit`, winit only clears the world.
impl Drop for Session {
    fn drop(&mut self) {
        // A game that is crashing may be half changed. Keep the last good save.
        if let Some(file) = &self.1
            && !thread::panicking()
        {
            file.write(&self.0);
        }
    }
}

fn autosave(
    time: Res<Time>,
    mut focus: MessageReader<WindowFocused>,
    mut session: ResMut<Session>,
) {
    let left = focus.read().filter(|window| !window.focused).count() > 0;
    let Session(game, Some(file)) = &mut *session else {
        return;
    };
    if file.timer.tick(time.delta()).just_finished() || left {
        file.write(game);
    }
}

fn registry() -> TypeRegistry {
    let mut registry = TypeRegistry::new();
    registry.register::<Game>();
    registry
}

fn encode(game: &Game) -> Result<String, ron::Error> {
    let registry = registry();
    let game = TypedReflectSerializer::new(game, &registry);
    let body = ron::ser::to_string_pretty(&game, default())?;
    Ok(format!("{HEADER}\n{body}\n"))
}

fn decode(bytes: &[u8]) -> Result<Game, String> {
    let text = str::from_utf8(bytes).map_err(|e| e.to_string())?;
    if text.lines().next() != Some(HEADER) {
        return Err("it is not a save of this version".into());
    }
    let registry = registry();
    let registration = registry.get(TypeId::of::<Game>()).expect("registered");
    let value = ron::Options::default()
        .from_str_seed(text, TypedReflectDeserializer::new(registration, &registry))
        .map_err(|e| e.to_string())?;
    Game::from_reflect(value.as_ref())
        .filter(Game::is_sound)
        .ok_or_else(|| "it holds a game that cannot be".into())
}

// The saved game, or a new one. A save that is not used is moved aside, never deleted.
fn open(folder: &Path, new: bool) -> (Game, Option<SaveFile>) {
    let path = folder.join(NAME);
    let keep = || Some(SaveFile::new(folder.to_path_buf()));
    let problem = match fs::read(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Game::new(), keep()),
        _ if new => "a new game was asked for".into(),
        Err(e) => e.to_string(),
        Ok(bytes) => match decode(&bytes) {
            Ok(game) => return (game, keep()),
            Err(problem) => problem,
        },
    };
    let kept = (1..)
        .map(|n| folder.join(format!("save-{n}.ron")))
        .find(|other| !other.exists())
        .expect("a number is free");
    match fs::rename(&path, &kept) {
        Ok(()) => {
            warn!(
                "Starting a new game, because {problem}. The old save is now {}",
                kept.display()
            );
            (Game::new(), keep())
        }
        Err(e) => {
            error!("This game is not kept: {problem}, and the old save cannot be moved: {e}");
            (Game::new(), None)
        }
    }
}

// The old save stays whole until the new one is on the disk.
fn replace(folder: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let temporary = folder.join(format!("{NAME}.{}.tmp", std::process::id()));
    let outcome = File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, folder.join(NAME)));
    if outcome.is_err() {
        // It may not exist, and the first problem is the one to report.
        let _ = fs::remove_file(&temporary);
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{EnemyKind, Item, MachineKind, SourceKind, SourceSpec};
    use crate::enemies::Mind;
    use crate::hotbar::{MOST, SLOTS};
    use crate::simulation::{FEEDER, MACHINE_HITS, Point, SWING, test_line};

    const TREE: &SourceSpec = SourceKind::Tree.spec();

    // An empty temporary folder, never the player's.
    fn folder(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!("delve-save-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        path
    }

    // Logs on the belt, the mill running, one tree half grown, a swing at another and a log
    // on its way to the player.
    fn busy() -> Game {
        let mut game = test_line();
        game.hotbar.add(Item::Axe, 1);
        game.hotbar.equip(2);
        let chop = |game: &mut Game, x, y| {
            game.swing_at(Point(x, y + TREE.rise));
        };
        for _ in 0..TREE.hits {
            chop(&mut game, -2., -2.);
            game.update(SWING, Point::default());
        }
        // Its logs would keep the tree down.
        game.drops.retain(|loot| loot.item != Item::Wood);
        for _ in 0..20 * 60 {
            game.update(1. / 60., Point::default());
        }
        game.hotbar.add(Item::Wood, 9);
        game.interact();
        for _ in 0..5 * 47 {
            game.update(1. / 47., Point::default());
        }
        game.put(SourceKind::Tree, -4, -1);
        chop(&mut game, -4., -1.);
        game.drop(Item::Wood, Point(game.player.0 + 1.2, game.player.1));
        game.update(SWING / 4., Point::default());

        assert!(!game.belt().cargo.is_empty() && game.mill().elapsed > 0.);
        assert!(
            game.sources
                .iter()
                .any(|t| t.cooldown > 0. && t.cooldown < 30.)
        );
        assert!(game.swing.is_some());
        assert!(game.drops.iter().any(|loot| loot.speed > 0.));
        game
    }

    // A few minutes of walking, feeding, collecting and chopping with uneven frames.
    fn play(game: &mut Game, frame: usize) {
        let step = |held: bool, x, y| if held { Point(x, y) } else { Point::default() };
        let dt = [1. / 60., 1. / 47., 0.1][frame % 3];
        let input = match frame / 40 % 8 {
            0 => step(true, -1., 0.),
            2 => step(true, 0., 1.),
            4 => step(true, 1., 0.),
            6 => step(true, 0., -1.),
            _ => step(false, 0., 0.),
        };
        game.update(dt, input);
        if frame.is_multiple_of(90) {
            game.interact();
        }
        if frame.is_multiple_of(100) {
            game.swing_at(Point(game.player.0 + 1., game.player.1));
        }
    }

    fn save(folder: &Path, game: &Game) {
        SaveFile::new(folder.to_path_buf()).write(game);
    }

    #[test]
    fn a_busy_factory_continues_exactly_where_it_was() {
        let folder = folder("round-trip");
        let mut game = busy();
        save(&folder, &game);
        let (mut loaded, file) = open(&folder, false);
        assert!(file.is_some());
        // The text holds every field, and floats to the last bit.
        assert_eq!(encode(&loaded).unwrap(), encode(&game).unwrap());
        for frame in 0..6000 {
            play(&mut game, frame);
            play(&mut loaded, frame);
            if frame % 500 == 0 {
                assert_eq!(encode(&loaded).unwrap(), encode(&game).unwrap(), "{frame}");
            }
        }
        assert_eq!(encode(&loaded).unwrap(), encode(&game).unwrap());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn enemies_continue_exactly_where_they_were() {
        let mut game = Game::new();
        for _ in 0..40 * 47 {
            game.update(1. / 47., Point::default());
        }
        // Some are on their way and some stand still.
        let roams = |g: &Game| {
            let mut all = g.enemies.list.iter();
            all.any(|e| matches!(e.mind, Mind::Roam { .. }))
        };
        assert!(game.enemies.list.len() > 5 && roams(&game));
        let mut loaded = decode(encode(&game).unwrap().as_bytes()).unwrap();
        assert_eq!(loaded.enemies, game.enemies);
        for frame in 0..3000 {
            play(&mut game, frame);
            play(&mut loaded, frame);
        }
        assert_eq!(encode(&loaded).unwrap(), encode(&game).unwrap());
    }

    #[test]
    fn the_same_kills_give_the_same_loot_after_loading() {
        // Ten of each kind, one after the other.
        fn hunt(game: &mut Game) -> Vec<(Item, Point)> {
            let mut loot = Vec::new();
            for i in 0..10 * EnemyKind::ALL.len() {
                let east = Point(game.player.0 + 1., game.player.1);
                game.enemies
                    .add(EnemyKind::ALL[i % EnemyKind::ALL.len()], east);
                while !game.enemies.list.is_empty() {
                    game.enemies.list[0].at = east;
                    game.swing_at(east);
                    game.update(SWING, Point::default());
                    game.hurt = 0.;
                }
                loot.extend(game.drops.drain(..).map(|l| (l.item, l.at)));
            }
            loot
        }
        let mut game = Game::default();
        game.hotbar.add(Item::BronzeSword, 1);
        game.hotbar.equip(0);
        let first = hunt(&mut game);
        let mut loaded = decode(encode(&game).unwrap().as_bytes()).unwrap();
        let next = hunt(&mut game);
        assert_eq!(hunt(&mut loaded), next);
        assert_ne!(first, next);
        // It holds what does not always drop.
        assert!(next.iter().any(|l| l.0 == Item::Hide));
    }

    #[test]
    fn what_is_worn_is_still_worn_after_loading() {
        let mut game = Game::default();
        game.worn.head = Some(Item::BoneHelm);
        game.worn.body = Some(Item::HideVest);
        let text = encode(&game).unwrap();
        assert_eq!(decode(text.as_bytes()).unwrap().worn, game.worn);
        // A save from before there was gear has nothing worn.
        let older: Vec<&str> = text.lines().filter(|l| !l.contains("body:")).collect();
        let loaded = decode(older.join("\n").as_bytes()).unwrap();
        assert_eq!(loaded.worn.head, game.worn.head);
        assert_eq!(loaded.worn.body, None);
    }

    #[test]
    fn a_bar_halfway_is_finished_after_loading() {
        let mut game = Game::default();
        assert!(game.set_up(MachineKind::Furnace, Point(3., 0.)));
        let furnace = &mut game.factory.machines[0];
        furnace.stock.add(Item::BronzeOre, 1);
        furnace.start();
        let half = MachineKind::Furnace.spec().recipes[0].seconds / 2.;
        game.update(half, Point::default());
        let mut loaded = decode(encode(&game).unwrap().as_bytes()).unwrap();
        loaded.update(half + 0.1, Point::default());
        let furnace = &loaded.factory.machines[0];
        assert_eq!(furnace.ready.count(Item::BronzeBar), 1);
        assert_eq!((furnace.working, furnace.elapsed), (None, 0.));
    }

    #[test]
    fn a_field_that_an_older_save_lacks_gets_its_default() {
        let game = busy();
        let text = encode(&game).unwrap();
        // One each from the game, the machines, a tree and a stack.
        let older: Vec<&str> = text
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                !["player:", "elapsed:", "cooldown:", "count:"]
                    .iter()
                    .any(|field| line.starts_with(field))
            })
            .collect();
        let loaded = decode(older.join("\n").as_bytes()).unwrap();
        assert_eq!(loaded.player, Point::default());
        assert_eq!(loaded.mill().elapsed, 0.);
        assert!(loaded.sources.iter().all(|t| t.cooldown == 0.));
        assert!(loaded.hotbar.slots.iter().flatten().all(|s| s.count == 0));
        assert!(!loaded.drops.is_empty() && loaded.drops.iter().all(|l| l.count == 1));
        // Nothing around them was lost.
        assert_eq!(loaded.sources.len(), game.sources.len());
        assert_eq!(loaded.belt().cargo, game.belt().cargo);
        assert_eq!(loaded.hotbar.equipped, game.hotbar.equipped);
    }

    #[test]
    fn a_save_from_before_the_enemies_is_a_peaceful_game_in_good_health() {
        let mut game = busy();
        game.enemies.wild = true;
        game.update(1., Point::default());
        game.worn.head = Some(Item::HideCap);
        (game.hurt, game.safe, game.shoved) = (3., 0.5, Point(1., 0.));
        let text = encode(&game).unwrap();
        // Each field of the game starts with four spaces, and what is in it with more.
        let mut new = false;
        let older = text.lines().filter(|line| {
            if line.starts_with("    ") && line.as_bytes()[4].is_ascii_lowercase() {
                let name = line.trim_start().split(':').next().unwrap();
                new = ["enemies", "worn", "hurt", "safe", "shoved"].contains(&name);
            }
            !new || *line == ")"
        });
        let older: Vec<&str> = older.collect();
        assert!(older.len() + 20 < text.lines().count());
        let mut loaded = decode(older.join("\n").as_bytes()).unwrap();
        assert_eq!(loaded.enemies, default());
        assert_eq!((loaded.worn, loaded.hurt, loaded.safe), default());
        assert_eq!(loaded.hotbar, game.hotbar);
        assert_eq!(loaded.sources.len(), game.sources.len());
        loaded.update(60., Point::default());
        assert!(loaded.enemies.list.is_empty() && loaded.is_sound());
    }

    #[test]
    fn a_save_that_cannot_be_used_is_kept_and_a_new_game_starts() {
        let folder = folder("unusable");
        let good = encode(&busy()).unwrap();
        let broken = |change: fn(&mut Game)| {
            let mut game = busy();
            change(&mut game);
            encode(&game).unwrap()
        };
        let cases = [
            good[..good.len() / 2].into(),
            good.replacen(HEADER, "// Delve save 3", 1),
            good.replacen("item: Axe", "item: Bow", 1),
            // One hotbar slot too few.
            good.replacen("None, None, None, None)", "None, None, None)", 1),
            broken(|g| g.hotbar.equipped = Some(SLOTS)),
            broken(|g| g.hotbar.slots[4] = g.hotbar.slots[0]),
            broken(|g| g.hotbar.slots[0].as_mut().unwrap().count = MOST + 1),
            broken(|g| g.player = Point(f32::NAN, 0.)),
            broken(|g| g.sources[0].hits = TREE.hits),
            broken(|g| g.drops[0].at = Point(100., 0.)),
            broken(|g| g.drops[0].from = Point(f32::NAN, 0.)),
            broken(|g| g.drops[0].wait = -1.),
            broken(|g| g.drops[0].speed = f32::INFINITY),
            broken(|g| g.drops[0].count = 0),
            broken(|g| g.drops[0].count = MOST + 1),
            broken(|g| g.factory.machines[0].hits = MACHINE_HITS),
            broken(|g| g.factory.machines[0].at = Point(-3.5, 0.)),
            broken(|g| g.factory.machines.truncate(1)),
            broken(|g| {
                g.factory.belts[0].route.0.remove(3);
            }),
            broken(|g| g.factory.belts[0].route.0.clear()),
            broken(|g| g.factory.belts[0].cargo[0].ticks = 100_000),
            broken(|g| g.factory.machines[0].stock.add(Item::Wood, MOST)),
            broken(|g| g.factory.machines[0].stock.add(Item::Axe, 1)),
            broken(|g| g.factory.belts[0].to = 0),
            broken(|g| g.sources.truncate(1)),
            broken(|g| g.hunger = f32::NAN),
            broken(|g| g.hurt = crate::simulation::MAX_HURT),
            broken(|g| g.safe = 1e9),
            broken(|g| g.worn.head = Some(Item::HideVest)),
            broken(|g| {
                g.enemies.add(EnemyKind::Wolf, Point(20., 0.));
                g.enemies.list[0].hurt = 99.;
            }),
            broken(|g| g.enemies.add(EnemyKind::Wolf, Point(20., 0.))).replacen(
                "kind: Wolf",
                "kind: Bear",
                1,
            ),
            broken(|g| g.worn.body = Some(Item::Axe)),
            broken(|g| {
                g.factory
                    .place(MachineKind::Stove, Point(FEEDER.0, FEEDER.1 + 1.))
            }),
            broken(|g| g.factory.machines[1].elapsed = -1.),
            "\u{0}\u{1}".into(),
        ];
        for (i, case) in cases.iter().enumerate() {
            assert_ne!(*case, good, "case {i}");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(NAME), case).unwrap();
            let (game, file) = open(&folder, false);
            assert_eq!(encode(&game).unwrap(), encode(&Game::new()).unwrap(), "{i}");
            assert!(file.is_some() && !folder.join(NAME).exists(), "case {i}");
            let kept = folder.join(format!("save-{}.ron", i + 1));
            assert_eq!(fs::read_to_string(kept).unwrap(), *case, "case {i}");
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn starting_over_keeps_the_old_save() {
        let folder = folder("new");
        save(&folder, &busy());
        let old = fs::read_to_string(folder.join(NAME)).unwrap();
        let (game, _) = open(&folder, true);
        assert!(game.factory.machines.is_empty());
        assert_eq!(fs::read_to_string(folder.join("save-1.ron")).unwrap(), old);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_write_that_fails_leaves_the_previous_save() {
        let folder = folder("failed-write");
        replace(&folder, "old").unwrap();
        // A folder in the way of the temporary file, as a full disk would be.
        let temporary = folder.join(format!("{NAME}.{}.tmp", std::process::id()));
        fs::create_dir(&temporary).unwrap();
        assert!(replace(&folder, "new").is_err());
        assert_eq!(fs::read_to_string(folder.join(NAME)).unwrap(), "old");
        fs::remove_dir_all(folder).unwrap();
    }

    fn app(folder: &Path) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            SavePlugin {
                folder: Some(folder.to_path_buf()),
                new: false,
            },
        ))
        .add_message::<WindowFocused>();
        app
    }

    fn game(app: &App) -> &Game {
        &app.world().resource::<Session>().0
    }

    #[test]
    fn quitting_saves_and_the_next_start_continues() {
        let folder = folder("quit");
        let mut first = app(&folder);
        first.world_mut().resource_mut::<Session>().0.hunger = 8.;
        // What winit does on the way out, also for Cmd+Q.
        first.world_mut().clear_all();
        assert_eq!(game(&app(&folder)).hunger, 8.);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn leaving_the_window_and_every_half_minute_of_play_save() {
        let folder = folder("when");
        let mut app = app(&folder);
        // The writes arrive here instead of on the disk.
        let (queue, saves) = channel();
        app.world_mut().resource_mut::<Session>().1 = Some(SaveFile {
            queue: Some(queue),
            writer: None,
            timer: Timer::from_seconds(EVERY, TimerMode::Repeating),
        });
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(250),
        ));
        let window = app.world_mut().spawn_empty().id();
        let focus = |app: &mut App, focused| {
            app.world_mut()
                .write_message(WindowFocused { window, focused });
            app.update();
        };
        focus(&mut app, true);
        assert_eq!(saves.try_iter().count(), 0);
        focus(&mut app, false);
        assert_eq!(saves.try_iter().count(), 1);
        for _ in 0..115 {
            app.update();
        }
        assert_eq!(saves.try_iter().count(), 0);
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(saves.try_iter().count(), 1);
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        for _ in 0..200 {
            app.update();
        }
        assert_eq!(saves.try_iter().count(), 0);
        drop(app);
        assert_eq!(saves.try_iter().count(), 1);
        fs::remove_dir_all(folder).unwrap_or_default();
    }
}
