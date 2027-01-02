// Controls for trying things out in the windowed game. playtests/README.md lists the keys.
use super::recording::{self, Recorder};
use super::stage::FRAME;
use super::*;
use bevy::input::keyboard::Key;
use pause::GameState;
use simulation::{REACH, SOLID_GAP};
use std::path::{Path, PathBuf};

pub const KEYS: &str = "\
Keys while you play:
  P          pause or continue
  N          one frame forward while paused
  I, O       slower, faster
  Backspace  start again, with changes to the scenario file
  G          show positions and collisions
  F          show frame rate, frame times and the number of entities
  B          save a report: a picture and a recording since the last start";

const SPEEDS: [f64; 7] = [0.1, 0.25, 0.5, 1., 2., 4., 8.];

#[derive(Resource)]
pub struct Live {
    // The file that a restart reads. Without it, a restart is a fresh game.
    scenario: Option<PathBuf>,
    overlay: bool,
    // The last report, for the window title.
    pub saved: Option<String>,
}

pub fn install(app: &mut App, scenario: Option<PathBuf>, captures: &Path) {
    recording::install(app, captures);
    record_from(app.world_mut(), scenario.as_deref());
    app.insert_resource(Live {
        scenario,
        overlay: false,
        saved: None,
    })
    .add_systems(
        Update,
        (controls.before(crate::play), (overlay, title).after(follow)),
    );
    let mut gizmos = app.world_mut().resource_mut::<GizmoConfigStore>();
    gizmos.config_mut::<DefaultGizmoConfigGroup>().0.line.width = 2.;
}

fn record_from(world: &mut World, scenario: Option<&Path>) {
    // A scenario is peaceful unless it says otherwise, and a new game is not.
    let setup = scenario.and_then(|path| Scenario::read(path).ok());
    let setup = setup.map_or("# A new game.\nwild".into(), |s| s.source);
    world.resource_mut::<Recorder>().begin(&setup);
}

// Replaces the game in the same window. Call it between frames or before the game's systems.
pub fn restart(world: &mut World, game: Game) {
    // Leaves the pause menu, which also takes its panel away.
    world
        .resource_mut::<NextState<GameState>>()
        .set_if_different(GameState::Playing);
    world.run_schedule(StateTransition);
    // The bar and the meters have no transform, and neither do sounds that play from nowhere.
    type Placed = Or<(
        With<Transform>,
        With<hud::Bar>,
        With<hud::Hunger>,
        With<hud::Hearts>,
        With<hud::Gear>,
        With<hud::Curtain>,
        With<crafting::Panel>,
        With<crafting::Strip>,
        With<AudioPlayer>,
    )>;
    let mut placed = world.query_filtered::<Entity, Placed>();
    let placed: Vec<Entity> = placed.iter(world).collect();
    for entity in placed {
        // A child is already gone with its parent.
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    world.insert_resource(Session(game, None));
    world.insert_resource(hud::ItemDrag::default());
    world.insert_resource(placement::Drag::default());
    world.insert_resource(crafting::Crafting::default());
    world.insert_resource(placement::Drawn::default());
    world.insert_resource(gamepad::Pad::default());
    world.insert_resource(gamepad::Stick::default());
    world.insert_resource(zoom::Zoom::default());
    world.resource_mut::<ButtonInput<Key>>().reset_all();
    world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
    world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
    world.resource_mut::<Time<Virtual>>().unpause();
    // Running all of Startup again would also repeat the engine's own setup.
    for outcome in [
        world.run_system_cached(setup),
        world.run_system_cached(hud::spawn),
        world.run_system_cached(crafting::spawn),
    ] {
        outcome.expect("the game can be drawn again");
    }
}

pub fn controls(world: &mut World) {
    use KeyCode::*;
    let mut windows = world.query::<&Window>();
    if !windows.single(world).is_ok_and(|w| w.focused) {
        return;
    }
    let keys = world.resource::<ButtonInput<KeyCode>>();
    let [pause, step, slower, faster, again, show] =
        [KeyP, KeyN, KeyI, KeyO, Backspace, KeyG].map(|key| keys.just_pressed(key));
    // The overlay is a resource of the engine, so a restart keeps it.
    #[cfg(feature = "dev")]
    if world.resource::<ButtonInput<KeyCode>>().just_pressed(KeyF)
        && let Some(mut config) = world.get_resource_mut()
    {
        super::performance::toggle(&mut config);
    }
    if show {
        let mut live = world.resource_mut::<Live>();
        live.overlay = !live.overlay;
    }
    // The menu holds the clock itself.
    let menu = *world.resource::<State<GameState>>().get() == GameState::Paused;
    let (pause, step) = (pause && !menu, step && !menu);
    let mut clock = world.resource_mut::<Time<Virtual>>();
    let speed = clock.relative_speed_f64();
    if slower && let Some(&next) = SPEEDS.iter().rev().find(|&&s| s < speed) {
        clock.set_relative_speed_f64(next);
    }
    if faster && let Some(&next) = SPEEDS.iter().find(|&&s| s > speed) {
        clock.set_relative_speed_f64(next);
    }
    if pause {
        if clock.is_paused() {
            clock.unpause();
        } else {
            clock.pause();
        }
    } else if step && clock.is_paused() {
        clock.advance_by(FRAME);
        let now = clock.as_generic();
        // The game reads this copy of the clock.
        *world.resource_mut::<Time>() = now;
    }
    if again {
        let scenario = world.resource::<Live>().scenario.clone();
        let game = match &scenario {
            Some(path) => Scenario::read(path).and_then(|s| s.build()),
            None => Ok(Game::new()),
        };
        match game {
            Ok(game) => {
                restart(world, game);
                record_from(world, scenario.as_deref());
                world.resource_mut::<Live>().saved = None;
                // Still held, so its key repeat is not a new press.
                world
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(Backspace);
            }
            Err(problem) => eprintln!("{problem}"),
        }
    }
}

fn overlay(
    mut gizmos: Gizmos,
    live: Res<Live>,
    session: Res<Session>,
    windows: Query<&Window>,
    zoom: Res<zoom::Zoom>,
    camera: Query<&Transform, With<Camera2d>>,
) {
    if !live.overlay {
        return;
    }
    let (Ok(window), Ok(camera)) = (windows.single(), camera.single()) else {
        return;
    };
    let g = &session.0;

    // Only the grid lines in view, and none outside the map.
    let center = camera.translation.truncate();
    let half = window.size() / 2. * zoom.scale();
    let edge = Vec2::splat((EDGE as f32 + 0.5) * TILE);
    let low = (center - half).max(-edge);
    let high = (center + half).min(edge);
    let first = (low / TILE - 0.5).ceil().as_ivec2();
    let last = (high / TILE - 0.5).floor().as_ivec2();
    let faint = Color::srgba(1., 1., 1., 0.18);
    for column in first.x..=last.x {
        let x = (column as f32 + 0.5) * TILE;
        gizmos.line_2d(Vec2::new(x, low.y), Vec2::new(x, high.y), faint);
    }
    for row in first.y..=last.y {
        let y = (row as f32 + 0.5) * TILE;
        gizmos.line_2d(Vec2::new(low.x, y), Vec2::new(high.x, y), faint);
    }

    let solid = Color::srgb(1., 0.35, 0.3);
    for tile in g.factory.tiles() {
        gizmos.rect_2d(pos(tile), Vec2::splat(2. * SOLID_GAP * TILE), solid);
    }
    for source in g.sources.iter().filter(|s| s.stands()) {
        gizmos.circle_2d(pos(source.at), source.kind.spec().gap * TILE, solid);
    }
    let player = pos(g.player);
    gizmos.circle_2d(player, REACH * TILE, Color::srgb(0.4, 0.9, 1.));
    gizmos.circle_2d(player, 3., Color::WHITE);
}

fn title(
    live: Res<Live>,
    clock: Res<Time<Virtual>>,
    mut windows: Query<&mut Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let mut parts = vec!["Delve".to_string()];
    if let Some(name) = live.scenario.as_ref().and_then(|path| path.file_stem()) {
        parts.push(name.to_string_lossy().into_owned());
    }
    if clock.relative_speed_f64() != 1. {
        parts.push(format!("{}x", clock.relative_speed_f64()));
    }
    if clock.is_paused() {
        parts.push("paused".into());
    }
    if live.overlay
        && let Ok((camera, t)) = cameras.single()
        && let Some(world) = placement::cursor_world(&window, camera, t)
    {
        let tile = (world / TILE).round().as_ivec2();
        parts.push(format!("{},{}", tile.x, tile.y));
    }
    if let Some(name) = &live.saved {
        parts.push(format!("saved {name}"));
    }
    let title = parts.join(" - ");
    if window.title != title {
        window.title = title;
    }
}

#[cfg(test)]
mod tests {
    use super::super::input::Input;
    use super::super::stage::Stage;
    use super::*;
    use pause::Control;
    use simulation::FEEDER;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn stage(scenario: Option<PathBuf>) -> Stage {
        let game = match &scenario {
            Some(path) => Scenario::read(path).unwrap().build().unwrap(),
            None => Game::new(),
        };
        let mut stage = Stage::new(game, false).unwrap();
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let captures = std::env::temp_dir().join(format!("delve-live-{}-{n}", std::process::id()));
        install(stage.app(), scenario, &captures);
        for _ in 0..3 {
            stage.frame(FRAME, vec![]);
        }
        stage
    }

    fn tap(stage: &mut Stage, key: KeyCode) {
        stage.frame(FRAME, vec![Input::Key(key, true)]);
        stage.frame(FRAME, vec![Input::Key(key, false)]);
    }

    fn sprites(stage: &mut Stage) -> usize {
        let world = stage.app().world_mut();
        world
            .query_filtered::<(), Or<(With<Sprite>, With<Node>)>>()
            .iter(world)
            .count()
    }

    fn clock(stage: &mut Stage) -> &Time<Virtual> {
        stage.app().world().resource::<Time<Virtual>>()
    }

    #[test]
    fn pausing_stops_the_line_and_a_step_moves_it_one_frame() {
        let mut stage = stage(Some(Scenario::path("production-line")));
        stage
            .app()
            .world_mut()
            .resource_mut::<Session>()
            .0
            .factory
            .machines[0]
            .stock
            .add(Item::Wood, 5);
        for _ in 0..10 {
            stage.frame(FRAME, vec![]);
        }
        tap(&mut stage, KeyCode::KeyP);
        let front = |stage: &Stage| stage.game().belt().cargo[0].ticks;
        let paused = front(&stage);
        for _ in 0..30 {
            stage.frame(FRAME, vec![]);
        }
        assert_eq!(front(&stage), paused);
        tap(&mut stage, KeyCode::KeyN);
        // One frame holds one tick of the line, and now and then two.
        let stepped = front(&stage);
        assert!((paused + 1..=paused + 2).contains(&stepped), "{stepped}");
        tap(&mut stage, KeyCode::KeyP);
        assert!(front(&stage) > stepped);
    }

    #[test]
    fn the_speed_stops_at_both_ends() {
        let mut stage = stage(None);
        for (key, limit) in [(KeyCode::KeyO, 8.), (KeyCode::KeyI, 0.1)] {
            for _ in 0..10 {
                tap(&mut stage, key);
            }
            assert_eq!(clock(&mut stage).relative_speed_f64(), limit);
        }
    }

    #[test]
    fn a_restart_replaces_the_game_and_its_sprites() {
        let mut stage = stage(Some(Scenario::path("production-line")));
        let before = sprites(&mut stage);
        let stored = stage.game().stored();
        tap(&mut stage, KeyCode::KeyO);
        tap(&mut stage, KeyCode::KeyP);
        stage
            .app()
            .world_mut()
            .resource_mut::<Session>()
            .0
            .factory
            .machines[0]
            .stock
            .add(Item::Wood, 100);
        stage.frame(FRAME, vec![Input::Key(KeyCode::Backspace, true)]);
        assert_eq!(stage.game().stored(), stored);
        // Holding the key repeats the press without another restart.
        stage
            .app()
            .world_mut()
            .resource_mut::<Session>()
            .0
            .factory
            .machines[1]
            .ready
            .add(Item::Planks, 9);
        stage.frame(FRAME, vec![Input::Key(KeyCode::Backspace, true)]);
        assert_eq!(stage.game().mill().ready.count(Item::Planks), 9);
        stage.frame(FRAME, vec![Input::Key(KeyCode::Backspace, false)]);
        assert_eq!(sprites(&mut stage), before);
        assert!(!clock(&mut stage).is_paused());
        assert_eq!(clock(&mut stage).relative_speed_f64(), 2.);

        // In the middle of a belt drag.
        let machine = stage.game().spots()[0].unwrap();
        let from = stage.screen(machine).unwrap();
        let to = stage.screen(Point(machine.0, machine.1 - 2.)).unwrap();
        stage.frame(FRAME, vec![Input::Cursor(Some(from))]);
        stage.frame(FRAME, vec![Input::Button(MouseButton::Left, true)]);
        stage.frame(FRAME, vec![Input::Cursor(Some(to))]);
        assert!(sprites(&mut stage) > before);
        tap(&mut stage, KeyCode::Backspace);
        stage.frame(FRAME, vec![Input::Button(MouseButton::Left, false)]);
        assert_eq!(sprites(&mut stage), before);
    }

    #[test]
    fn every_enemy_is_drawn_once_also_after_a_restart() {
        use enemies::{Facing, Mind};
        let mut stage = stage(Some(Scenario::path("enemies-wander")));
        // The id, row and facing of each sprite, and of each enemy.
        let compare = |stage: &mut Stage, count: usize| {
            let world = stage.app().world_mut();
            let mut query = world.query::<(&enemy_sprites::EnemySprite, &Transform, &Sprite)>();
            let drawn = query.iter(world);
            let mut drawn: Vec<(u32, f32, bool)> = drawn
                .map(|(e, t, s)| (e.0, 50.4 - t.translation.z, s.flip_x))
                .collect();
            drawn.sort_by_key(|d| d.0);
            let all = &stage.game().enemies.list;
            assert_eq!((drawn.len(), all.len()), (count, count));
            for (d, e) in drawn.iter().zip(all) {
                assert_eq!((d.0, d.2), (e.id, e.facing == Facing::Left));
                assert!((d.1 - e.at.1).abs() < 0.001);
            }
        };
        for _ in 0..120 {
            stage.frame(FRAME, vec![]);
            compare(&mut stage, 6);
        }
        let mut all = stage.game().enemies.list.iter();
        assert!(all.any(|e| matches!(e.mind, Mind::Roam { .. })));
        tap(&mut stage, KeyCode::Backspace);
        compare(&mut stage, 6);
        // One that is gone takes its sprite along.
        let mut session = stage.app().world_mut().resource_mut::<Session>();
        session.0.enemies.list.remove(2);
        stage.frame(FRAME, vec![]);
        compare(&mut stage, 5);
    }

    #[test]
    fn a_restart_draws_the_hearts_and_the_worn_gear_once() {
        let mut stage = stage(Some(Scenario::path("enemies-gear")));
        let count = |stage: &mut Stage| {
            let world = stage.app().world_mut();
            let mut hud = world.query::<AnyOf<(&hud::Hearts, &hud::Gear, &hud::Curtain)>>();
            let hud = hud.iter(world).count();
            let slots = world.query::<&hud::WornSlot>().iter(world).count();
            (hud, slots, sprites(stage))
        };
        let before = count(&mut stage);
        assert_eq!((before.0, before.1), (3, 2));
        let game = &mut stage.app().world_mut().resource_mut::<Session>().0;
        game.worn.head = Some(Item::BoneHelm);
        (game.hurt, game.safe) = (7., simulation::WAKING);
        game.enemies.list.clear();
        for _ in 0..3 {
            stage.frame(FRAME, vec![]);
        }
        tap(&mut stage, KeyCode::Backspace);
        assert_eq!(count(&mut stage), before);
        let game = stage.game();
        assert_eq!((game.worn.head, game.hurt), (None, 0.));
    }

    #[test]
    fn a_recorded_new_game_is_as_wild_as_the_game_itself() {
        let mut stage = stage(None);
        let folder = stage.world().resource::<Recorder>().folder.clone();
        let recording = Scenario::read(&folder.join("latest.txt")).unwrap();
        assert!(recording.build().unwrap().enemies.wild && stage.game().enemies.wild);
        tap(&mut stage, KeyCode::Backspace);
        assert!(stage.game().enemies.wild);
    }

    #[test]
    fn a_run_without_a_window_is_silent_and_a_restart_removes_its_sounds() {
        let mut stage = stage(None);
        let sounds = |stage: &mut Stage| {
            let world = stage.app().world_mut();
            let mut query = world.query::<(&AudioPlayer, Has<AudioSink>)>();
            let playing = query.iter(world).map(|(_, playing)| playing);
            playing.collect::<Vec<bool>>()
        };
        tap(&mut stage, KeyCode::Digit1);
        // Asked for, but never played.
        assert_eq!(sounds(&mut stage), [false]);
        tap(&mut stage, KeyCode::Backspace);
        assert!(sounds(&mut stage).is_empty());
    }

    #[test]
    fn the_menu_holds_the_game_and_a_restart_leaves_it() {
        let mut stage = stage(Some(Scenario::path("production-line")));
        let paused = |stage: &Stage| {
            *stage.world().resource::<State<GameState>>().get() == GameState::Paused
        };
        let line = |stage: &Stage| {
            let g = stage.game();
            (g.belt().cargo.clone(), g.mill().elapsed, g.stored())
        };
        stage
            .app()
            .world_mut()
            .resource_mut::<Session>()
            .0
            .factory
            .machines[0]
            .stock
            .add(Item::Wood, 5);
        for _ in 0..60 {
            stage.frame(FRAME, vec![]);
        }

        // It keeps a development pause, and `P` and `N` do nothing under it.
        tap(&mut stage, KeyCode::KeyP);
        tap(&mut stage, KeyCode::Escape);
        assert!(paused(&stage));
        let before = line(&stage);
        tap(&mut stage, KeyCode::KeyN);
        tap(&mut stage, KeyCode::KeyP);
        for _ in 0..60 {
            stage.frame(FRAME, vec![]);
        }
        assert_eq!(line(&stage), before);
        tap(&mut stage, KeyCode::Escape);
        assert!(!paused(&stage));
        assert!(clock(&mut stage).is_paused());
        tap(&mut stage, KeyCode::KeyP);

        tap(&mut stage, KeyCode::Escape);
        assert!(stage.control(Control::Play, 0.).is_ok());
        tap(&mut stage, KeyCode::Backspace);
        assert!(!paused(&stage));
        assert!(!clock(&mut stage).is_paused());
        assert!(stage.control(Control::Play, 0.).is_err());
        let world = stage.app().world_mut();
        let mut meters = world.query_filtered::<(), With<hud::Hunger>>();
        assert_eq!(meters.iter(world).count(), 1);
        let mut hearts = world.query_filtered::<(), With<hud::Hearts>>();
        assert_eq!(hearts.iter(world).count(), 1);
        let mut curtains = world.query_filtered::<(), With<hud::Curtain>>();
        assert_eq!(curtains.iter(world).count(), 1);
    }

    #[test]
    fn a_restart_closes_the_crafting_panel_and_keeps_one_button() {
        let mut stage = stage(None);
        tap(&mut stage, KeyCode::KeyC);
        let count = |stage: &mut Stage| {
            let world = stage.app().world_mut();
            let panels = world.query::<&crafting::Panel>().iter(world).count();
            let mut buttons = world.query::<&crafting::Toggle>();
            (panels, buttons.iter(world).count())
        };
        assert_eq!(count(&mut stage), (1, 1));
        tap(&mut stage, KeyCode::Backspace);
        assert_eq!(count(&mut stage), (0, 1));
        let open = stage.world().resource::<crafting::Crafting>().open;
        assert_eq!(open, None);
    }

    #[test]
    fn a_broken_scenario_keeps_the_current_game() {
        let path = std::env::temp_dir().join(format!("delve-live-{}.txt", std::process::id()));
        fs::write(&path, "empty\nfeeder -3,0\n").unwrap();
        let mut stage = stage(Some(path.clone()));
        fs::write(&path, "empty\nfly\n").unwrap();
        tap(&mut stage, KeyCode::Backspace);
        assert_eq!(stage.game().spots()[0], Some(FEEDER));
        fs::write(&path, "empty\n").unwrap();
        tap(&mut stage, KeyCode::Backspace);
        assert_eq!(stage.game().spots()[0], None);
        fs::remove_file(path).unwrap();
    }
}
