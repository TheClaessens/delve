mod cursor;
#[cfg(debug_assertions)]
mod dev;
mod forage;
mod gamepad;
mod ground;
mod hotbar;
mod hud;
mod pause;
mod placement;
mod save;
mod simulation;
mod sound;
mod stove;
mod trees;
mod wind;
mod zoom;
use bevy::app::PluginGroupBuilder;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::settings::SettingsPlugin;
use bevy::sprite::Anchor;
use bevy::{prelude::*, window::WindowResizeConstraints};
use hotbar::Item;
use simulation::{CYCLE, EDGE, Event, Game, IMPACT, Point, Route, SWING, TREE_RISE, Target};

const TILE: f32 = 48.;
// The lower rail shifts the horizontal tread two source pixels above center.
const TREAD_RISE: f32 = 2. * TILE / 16.;
// The visible log is 12 pixels high and the tread is 8 pixels high.
const BELT_LOG_SIZE: f32 = TILE * 8. / 12.;
// Leave room for a centered log on the tile adjacent to either machine.
const MACHINE_SIZE: f32 = 2. * TILE - BELT_LOG_SIZE;
const AXE_SIZE: f32 = 42.;

// The second field is there only in the game a player keeps.
#[derive(Resource)]
struct Session(Game, Option<save::SaveFile>);

// One message for everything that happened in the rules, read by whatever reacts to it.
#[derive(Message)]
struct Happened(Event);

#[derive(Component)]
struct Worker;
#[derive(Component)]
struct HeldAxe;
type AxeOnly = (With<HeldAxe>, Without<Worker>);
#[derive(Component)]
struct GroundItem(Point);
#[derive(Component, Clone, Copy)]
enum Selector {
    Swing,
    Interact,
}
#[derive(Component)]
struct Progress;
type ProgressBar = (With<Progress>, Without<Worker>, Without<HeldAxe>);
#[derive(Component)]
struct BeltLog(usize);
#[derive(Component)]
struct ArrowStrip {
    source: Rect,
    direction: Vec2,
}
#[derive(Component, Clone, Copy)]
enum Count {
    Stored,
    Ready,
    StoveWood,
    StoveMushrooms,
    Stews,
}

fn main() {
    #[cfg(debug_assertions)]
    dev::main();
    #[cfg(not(debug_assertions))]
    player(std::env::args().nth(1).as_deref() == Some("new"));
}

// The game as a player gets it, which continues from the save. `new` starts over.
fn player(new: bool) {
    let folder = save::folder();
    windowed(Game::new())
        .add_plugins(save::SavePlugin { folder, new })
        .run();
}

fn window() -> Window {
    Window {
        title: "Delve".into(),
        resolution: (1152, 720).into(),
        resize_constraints: WindowResizeConstraints {
            min_width: hud::MIN_WINDOW_WIDTH,
            min_height: 360.,
            ..default()
        },
        ..default()
    }
}

fn default_plugins() -> PluginGroupBuilder {
    let plugins = DefaultPlugins.build().set(ImagePlugin::default_nearest());
    // The development features add an overlay for 3D rendering, which panics without it.
    #[cfg(feature = "dev")]
    let plugins = plugins.disable::<bevy::dev_tools::render_debug::RenderDebugOverlayPlugin>();
    plugins
}

fn windowed(game: Game) -> App {
    let mut app = App::new();
    app.add_plugins(
        default_plugins()
            .set(WindowPlugin {
                primary_window: Some(window()),
                ..default()
            })
            // A clicked button would take Enter and Space, which a recording cannot replay.
            .disable::<PointerFocusPlugin>(),
    )
    // Reads and writes the player's settings, so runs without a window leave it out.
    .add_plugins(SettingsPlugin::new(pause::APP_NAME));
    install(&mut app, game);
    app
}

fn install(app: &mut App, game: Game) {
    // The engine lays out texts only while one is in view and forgets what changed meanwhile.
    app.register_required_components::<Text2d, NoFrustumCulling>();
    app.add_plugins((cursor::plugin, trees::plugin, wind::plugin))
        .add_plugins((forage::plugin, stove::plugin))
        .insert_resource(Session(game, None))
        .insert_resource(ClearColor(Color::srgb_u8(43, 74, 68)))
        .init_resource::<hud::ItemDrag>()
        .init_resource::<placement::Drag>()
        .add_message::<Happened>()
        .add_plugins((sound::plugin, gamepad::plugin, pause::plugin, zoom::plugin))
        .add_systems(Startup, (setup, hud::spawn, placement::restore))
        .add_systems(
            Update,
            (
                play.run_if(pause::playing),
                follow,
                hud::equip.run_if(pause::playing),
                placement::pointer.run_if(pause::playing),
                announce,
                draw.run_if(pause::playing),
                highlight.run_if(pause::playing),
                bob_drops.run_if(pause::playing),
                move_logs,
                animate_belt,
                counts,
                hud::show,
                hud::hunger,
            )
                .chain(),
        );
}

fn pos(p: Point) -> Vec2 {
    Vec2::new(p.0, p.1) * TILE
}

fn tile(sheet: &Handle<Image>, x: u32, y: u32, h: u32, size: f32) -> Sprite {
    let origin = Vec2::new(x as f32, y as f32) * 16.;
    Sprite {
        image: sheet.clone(),
        rect: Some(Rect::from_corners(
            origin,
            origin + Vec2::new(16., 16. * h as f32),
        )),
        custom_size: Some(Vec2::new(size, size * h as f32)),
        ..default()
    }
}

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn block(w: f32, h: f32, color: u32) -> Sprite {
    Sprite::from_color(rgb(color), Vec2::new(w, h))
}

fn planks(c: &mut ChildSpawnerCommands, x: f32) {
    for i in 0..3 {
        let y = 9. - i as f32 * 9.;
        c.spawn((block(32., 10., 0x302432), Transform::from_xyz(x, y, 2.)));
        c.spawn((block(26., 6., 0xffbe70), Transform::from_xyz(x, y, 3.)));
    }
}

fn counter(kind: Count, x: f32, y: f32) -> impl Bundle {
    (
        kind,
        Text2d::new("0"),
        TextFont {
            font_size: FontSize::Px(20.),
            ..default()
        },
        Transform::from_xyz(x, y, 4.),
    )
}

const STOCK_WIDTH: f32 = 102.;

fn stock_panel(commands: &mut Commands, town: &Handle<Image>, at: Vec3, item: Count) -> Entity {
    commands
        .spawn((
            block(STOCK_WIDTH, 50., 0x302432),
            Transform::from_translation(at),
        ))
        .with_children(|c| {
            c.spawn((block(98., 44., 0x523e48), Transform::from_xyz(0., 0., 1.)));
            c.spawn(counter(item, 16., 0.));
            match item {
                Count::Stored => {
                    c.spawn((tile(town, 10, 8, 1, 36.), Transform::from_xyz(-26., 0., 2.)));
                }
                Count::Ready => planks(c, -26.),
                Count::StoveWood | Count::StoveMushrooms | Count::Stews => {
                    unreachable!("the stove has its own panel")
                }
            }
        })
        .id()
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
    session: Res<Session>,
) {
    let town = assets.load("town.png");
    let factory = assets.load("factory.png");
    // Multisampling samples past the edge of a tile, which shows as dotted lines along a falling
    // tree and as seams between zoom levels.
    commands.spawn((Camera2d, Msaa::Off));
    ground::spawn(&mut commands, &mut images);
    for (i, t) in session.0.trees.iter().enumerate() {
        let gold = t.at.0 + t.at.1 > 10. || i % 7 == 2;
        let sprite = tile(&town, if gold { 3 } else { 4 }, 0, 2, TILE);
        commands.spawn(trees::bundle(i, t, sprite));
    }
    for (i, patch) in session.0.patches.iter().enumerate() {
        commands.spawn(forage::bundle(i, patch, &assets));
    }
    for &(item, at) in &session.0.drops {
        let p = pos(at);
        commands
            .spawn((
                GroundItem(at),
                // The icon sits two layers above this, just under a worker on the same row.
                Transform::from_xyz(p.x, p.y, 48.4 - at.1),
                Visibility::default(),
            ))
            .with_children(|c| hud::icon(c, item, &assets));
    }
    commands
        .spawn((Worker, tile(&factory, 0, 10, 1, 54.), Transform::default()))
        .with_children(|c| {
            c.spawn((
                HeldAxe,
                tile(&town, 7, 10, 1, AXE_SIZE),
                // The bottom of the handle, which is where the hand holds it.
                Anchor(Vec2::new(0., -6. / 16.)),
                Transform::default(),
                Visibility::Hidden,
            ));
            c.spawn(forage::held_food());
        });
    for selector in [Selector::Swing, Selector::Interact] {
        commands
            .spawn((
                selector,
                Sprite::from_color(Color::NONE, Vec2::ONE),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|c| {
                for side in [-1., 1.] {
                    for end in [-1., 1.] {
                        c.spawn((
                            block(15., 4., 0xfff6b6),
                            Transform::from_xyz(side * 27., end * 33., 1.),
                        ));
                        c.spawn((
                            block(4., 15., 0xfff6b6),
                            Transform::from_xyz(side * 33., end * 27., 1.),
                        ));
                    }
                }
            });
    }
}

// The direction of the walking keys and the pad. A short one walks slowly.
fn walking(keys: &ButtonInput<KeyCode>, stick: &gamepad::Stick) -> Vec2 {
    use KeyCode::*;
    let down = |a, b| {
        if keys.pressed(a) || keys.pressed(b) {
            1.
        } else {
            0.
        }
    };
    let x = down(KeyD, ArrowRight) - down(KeyA, ArrowLeft);
    let y = down(KeyW, ArrowUp) - down(KeyS, ArrowDown);
    Vec2::new(x, y) + stick.0
}

fn play(
    keys: Res<ButtonInput<KeyCode>>,
    stick: Res<gamepad::Stick>,
    time: Res<Time>,
    mut session: ResMut<Session>,
) {
    let walk = walking(&keys, &stick);
    session.0.update(time.delta_secs(), Point(walk.x, walk.y));
    if keys.just_pressed(KeyCode::KeyE) {
        session.0.interact();
    }
}

// Runs after everything that changes the game, so a message leaves in the same frame.
fn announce(mut session: ResMut<Session>, mut happened: MessageWriter<Happened>) {
    happened.write_batch(session.0.events.drain(..).map(Happened));
}

fn follow(
    session: Res<Session>,
    zoom: Res<zoom::Zoom>,
    windows: Query<&Window>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(window) = windows.single() else { return };
    let half = window.size() * 0.5 * zoom.scale();
    let edge = Vec2::splat((EDGE as f32 + 0.5) * TILE);
    let limit = (edge - half).max(Vec2::ZERO);
    // The camera may pass the southern edge, so the bar and the meter never cover the player.
    let south = (edge + Vec2::Y * hud::HEIGHT * zoom.scale() - half).max(Vec2::ZERO);
    let center = pos(session.0.player).clamp(-south, limit);
    // The corner of the view goes on the pixel grid, also when the window has an odd size.
    let center = zoom.snap(center - half) + half;
    for mut t in &mut camera {
        t.translation = center.extend(t.translation.z);
    }
}

// Rotation and hand position of the held axe, relative to the worker. `progress` runs
// from 0 to 1 over a swing and `aim` points from the player to the swing's target.
fn axe_pose(progress: f32, aim: Vec2, left: bool) -> (f32, Vec2) {
    // Solved for the unmirrored art, which faces left, then mirrored.
    let side = if left { -1. } else { 1. };
    let elevation = aim.y.atan2(aim.x * side);
    let reach = Vec2::new(-elevation.cos(), elevation.sin());
    // Turns the upright handle onto the aim.
    let hit = std::f32::consts::FRAC_PI_2 - elevation;
    let chest = Vec2::new(0., -8.);
    let rest = (0.17, Vec2::new(-22., -15.));
    let impact = IMPACT / SWING;
    let keys = [
        (0., rest),
        (impact * 0.6, (hit - 1.9, chest - reach * 10.)),
        (impact, (hit, chest + reach * 16.)),
        (impact + 0.15, (hit + 0.3, chest + reach * 16.)),
        (1., rest),
    ];
    let p = progress.clamp(0., 1.);
    let i = keys[1..].iter().position(|k| p <= k.0).unwrap();
    let ((start, from), (end, to)) = (keys[i], keys[i + 1]);
    let mut t = (p - start) / (end - start);
    // The chop speeds up into the hit.
    if i == 1 {
        t *= t;
    }
    let angle = from.0 + (to.0 - from.0) * t;
    let offset = from.1.lerp(to.1, t);
    (-side * angle, Vec2::new(-side * offset.x, offset.y))
}

fn draw(
    session: Res<Session>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    stick: Res<gamepad::Stick>,
    zoom: Res<zoom::Zoom>,
    mut worker: Query<(&mut Transform, &mut Sprite), With<Worker>>,
    mut axe: Query<(&mut Transform, &mut Sprite, &mut Visibility), AxeOnly>,
    mut progress: Query<(&mut Transform, &mut Visibility), ProgressBar>,
) {
    let g = &session.0;
    let walk = walking(&keys, &stick);
    // Walking almost straight up or down keeps the facing.
    let sideways = walk.x.abs() > walk.length() / 4.;
    let held = g.hotbar.held() == Some(Item::Axe);
    let swing = g.swing.as_ref().filter(|_| held);
    let aim = swing.map_or(Vec2::ZERO, |s| pos(s.aim) - pos(s.from));
    let mut left = false;
    for (mut t, mut sprite) in &mut worker {
        let mut p = pos(g.player);
        if walk != Vec2::ZERO {
            p.y += (time.elapsed_secs() * 14.).sin().abs() * 4.;
        }
        // A swing holds the worker toward its aim until it ends.
        if swing.is_none() {
            if sideways {
                sprite.flip_x = walk.x < 0.;
            }
        } else if aim.x != 0. {
            sprite.flip_x = aim.x < 0.;
        }
        left = sprite.flip_x;
        // On the camera's grid, so the worker stays still in the middle of the view.
        t.translation = zoom.snap(p).extend(50.5 - g.player.1);
    }
    let swung = swing.map_or(0., |s| s.elapsed / SWING);
    let (angle, offset) = axe_pose(swung, aim, left);
    for (mut t, mut sprite, mut visible) in &mut axe {
        sprite.flip_x = !left;
        // Just above the worker, and still below trees a row further south.
        t.translation = offset.extend(0.05);
        t.rotation = Quat::from_rotation_z(angle);
        *visible = if held {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (mut t, mut visible) in &mut progress {
        let fraction = g.line.elapsed / CYCLE;
        t.scale.x = fraction;
        t.translation = Vec3::new((fraction - 1.) * 48., -28., 1.);
        *visible = if fraction > 0. {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn highlight(
    session: Res<Session>,
    drag: Res<hud::ItemDrag>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut selectors: Query<(&Selector, &mut Transform, &mut Visibility)>,
) {
    let g = &session.0;
    let axe_target = windows
        .single()
        .ok()
        .zip(cameras.single().ok())
        .filter(|_| g.hotbar.held() == Some(Item::Axe) && drag.source().is_none() && !drag.over_bar)
        .and_then(|(window, (camera, t))| placement::cursor_world(window, camera, t))
        .and_then(|world| placement::swing_aim(g, world))
        .and_then(|aim| g.tree_at(aim));
    for (selector, mut t, mut visible) in &mut selectors {
        let p = match selector {
            Selector::Swing => axe_target.map(|i| pos(g.trees[i].at) + Vec2::Y * TREE_RISE * TILE),
            Selector::Interact => g
                .target()
                .map(|target| pos(g.standing()[target as usize].unwrap()) + Vec2::Y * 9.),
        };
        let Some(p) = p else {
            *visible = Visibility::Hidden;
            continue;
        };
        *visible = Visibility::Visible;
        t.translation = p.extend(90.);
    }
}

fn bob_drops(
    mut commands: Commands,
    session: Res<Session>,
    time: Res<Time>,
    mut drops: Query<(Entity, &GroundItem, &mut Transform)>,
) {
    for (entity, drop, mut t) in &mut drops {
        if session.0.drops.iter().any(|&(_, at)| at == drop.0) {
            t.translation.y = (pos(drop.0).y + (time.elapsed_secs() * 4.).sin() * 3.).round();
        } else {
            commands.entity(entity).despawn();
        }
    }
}

fn counts(session: Res<Session>, mut labels: Query<(&Count, &mut Text2d)>) {
    let g = &session.0;
    for (kind, mut label) in &mut labels {
        let value = match kind {
            Count::Stored => g.line.stored,
            Count::Ready => g.line.ready,
            Count::StoveWood => g.stove.wood,
            Count::StoveMushrooms => g.stove.mushrooms,
            Count::Stews => g.stove.ready,
        }
        .to_string();
        if label.0 != value {
            label.0 = value;
        }
    }
}

// A junction occupies the turn tile. The straight runs on either side
// use their own end caps, including the single-tile vertical run.
fn belt_tile(route: &Route, factory: &Handle<Image>, i: usize) -> (Sprite, Transform) {
    let (at, heading) = route.pose(i as f32 + 0.5);
    let vertical = heading.abs() == std::f32::consts::FRAC_PI_2;
    if route.is_junction(i) {
        // Tiny Factory tile 88 has its opening at the bottom.
        let mut junction = tile(factory, 4, 7, 1, TILE);
        junction.flip_y = route.pose(i as f32).0.1 > at.1 || route.pose(i as f32 + 1.).0.1 > at.1;
        return (junction, Transform::from_translation(pos(at).extend(11.)));
    }

    let starts = i == 0 || route.pose(i as f32 - 1.).1 != heading;
    let ends = i + 1 == route.len() || route.pose(i as f32 + 1.5).1 != heading;
    let (x, y) = match (vertical, starts, ends) {
        (true, true, true) => (2, 1),
        (true, true, false) => (4, 5),
        (true, false, true) => (4, 3),
        (true, false, false) => (4, 4),
        (false, true, true) => (0, 4),
        (false, true, false) => (1, 4),
        (false, false, true) => (3, 4),
        (false, false, false) => (2, 4),
    };
    let mut sprite = tile(factory, x, y, 1, TILE);
    // Compare positions: atan2 can return a value just below PI for a leftward heading.
    sprite.flip_x = route.pose(i as f32 + 1.).0.0 < at.0;
    sprite.flip_y = heading < 0.;
    (sprite, Transform::from_translation(pos(at).extend(0.)))
}

// Only scroll the repeating tread. The rails and end caps stay on the base sprite.
fn arrow_strip(base: &Sprite, mut transform: Transform) -> Option<(ArrowStrip, Sprite, Transform)> {
    let origin = base.rect?.min / 16.;
    let pixel = TILE / 16.;
    let (start, size, direction) = match (origin.x as u32, origin.y as u32) {
        (column @ 0..=3, 4) => {
            let left = if column <= 1 { 2. } else { 0. };
            let right = if matches!(column, 0 | 3) { 2. } else { 0. };
            let dx = (left - right) * 0.5;
            transform.translation.x += if base.flip_x { -dx } else { dx } * pixel;
            transform.translation.y += TREAD_RISE;
            (
                Vec2::new(32. + left, 67.),
                Vec2::new(16. - left - right, 6.),
                Vec2::NEG_X,
            )
        }
        (2, 1) | (4, 3..=5) => {
            let top = if origin.y <= 3. { 3. } else { 0. };
            let bottom = if origin.y == 1. || origin.y == 5. {
                4.
            } else {
                0.
            };
            let dy = (bottom - top) * 0.5;
            transform.translation.y += if base.flip_y { -dy } else { dy } * pixel;
            (
                Vec2::new(67., 56. + top),
                Vec2::new(10., 16. - top - bottom),
                Vec2::Y,
            )
        }
        _ => return None,
    };
    transform.translation.z = 1.;
    let source = Rect::from_corners(start, start + size);
    let sprite = Sprite {
        image: base.image.clone(),
        rect: Some(source),
        custom_size: Some(size * pixel),
        flip_x: base.flip_x,
        flip_y: base.flip_y,
        ..default()
    };
    Some((ArrowStrip { source, direction }, sprite, transform))
}

fn animate_belt(session: Res<Session>, mut strips: Query<(&ArrowStrip, &mut Sprite)>) {
    // Two identical arrows per tile. Sample the atlas in world-pixel increments.
    let pixels = (session.0.line.belt_travel() * TILE).round() % (TILE / 2.);
    let shift = pixels * 16. / TILE;
    for (strip, mut sprite) in &mut strips {
        let offset = strip.direction * shift;
        let rect = Rect::from_corners(strip.source.min + offset, strip.source.max + offset);
        if sprite.rect != Some(rect) {
            sprite.rect = Some(rect);
        }
    }
}

fn move_logs(session: Res<Session>, mut logs: Query<(&BeltLog, &mut Transform, &mut Visibility)>) {
    for (log, mut t, mut visible) in &mut logs {
        if let Some((at, angle)) = session.0.line.visible_log_pose(log.0) {
            t.rotation = Quat::from_rotation_z(angle);
            let mut center = pos(at);
            if angle.abs() != std::f32::consts::FRAC_PI_2 {
                center.y += TREAD_RISE;
            }
            t.translation = center.round().extend(10.);
            *visible = Visibility::Visible;
        } else {
            *visible = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::{BELT_LEN, FEEDER, test_line};

    #[test]
    fn scrolling_treads_only_sample_the_two_arrow_colors() {
        use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
        let atlas = Image::from_buffer(
            include_bytes!("../assets/factory.png"),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::nearest(),
            default(),
        )
        .unwrap();
        // Sample a known tread and chevron from the middle horizontal tile.
        let colors = [
            atlas.get_color_at(32, 67).unwrap(),
            atlas.get_color_at(33, 67).unwrap(),
        ];
        assert_ne!(colors[0], colors[1]);
        for (x, y) in [
            (0, 4),
            (1, 4),
            (2, 4),
            (3, 4),
            (2, 1),
            (4, 3),
            (4, 4),
            (4, 5),
        ] {
            let base = tile(&Handle::default(), x, y, 1, TILE);
            let (strip, _, _) = arrow_strip(&base, Transform::default()).unwrap();
            // The arrows repeat every eight source pixels. Check the full
            // swept area so a rail cannot flash between animation frames.
            for shift in 0..=8 {
                let start = (strip.source.min + strip.direction * shift as f32).as_uvec2();
                let end = start + strip.source.size().as_uvec2();
                for row in start.y..end.y {
                    for col in start.x..end.x {
                        let color = atlas.get_color_at(col, row).unwrap();
                        assert!(
                            colors.contains(&color),
                            "unexpected pixel at ({col}, {row})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn leftward_belts_mirror_rightward_belts() {
        let right = test_line().route;
        let left = Route(right.0.iter().map(|p| Point(-p.0, p.1)).collect());
        for i in 0..BELT_LEN {
            let (a, at) = belt_tile(&right, &Handle::default(), i);
            let (b, bt) = belt_tile(&left, &Handle::default(), i);
            let horizontal = !right.is_junction(i) && i != 3;
            assert_eq!((a.flip_x, b.flip_x), (false, horizontal), "tile {i}");
            assert_eq!((a.rect, a.flip_y), (b.rect, b.flip_y));
            assert_eq!(at.translation * Vec3::new(-1., 1., 1.), bt.translation);
            let (Some((a, a_sprite, at)), Some((b, b_sprite, bt))) =
                (arrow_strip(&a, at), arrow_strip(&b, bt))
            else {
                assert!(right.is_junction(i));
                continue;
            };
            // A mirrored sprite also mirrors the apparent scroll direction.
            assert_eq!((a.source, a.direction), (b.source, b.direction));
            assert_eq!((a_sprite.flip_x, b_sprite.flip_x), (false, horizontal));
            assert_eq!(at.translation * Vec3::new(-1., 1., 1.), bt.translation);
        }
    }

    #[test]
    fn arrows_track_log_distance_on_both_axes() {
        let mut game = Game {
            player: Point(FEEDER.0, -1.),
            line: test_line(),
            ..simulation::test_game()
        };
        game.hotbar.add(Item::Wood, 1);
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game, None))
            .add_systems(Update, animate_belt);
        let mut strips = vec![];
        for i in 0..BELT_LEN {
            let (base, t) = belt_tile(&test_line().route, &Handle::default(), i);
            if let Some(strip) = arrow_strip(&base, t) {
                let origin = strip.0.source.min;
                strips.push((app.world_mut().spawn(strip).id(), origin, i));
            }
        }
        assert_eq!(strips.len(), 5);
        for tick in 0..=160 {
            app.update();
            let world = app.world_mut();
            let (p, _) = world.resource::<Session>().0.line.log_pose(0).unwrap();
            let distance = ((p.0 + 2.5 + p.1) * TILE).round() % (TILE / 2.);
            for &(id, origin, i) in &strips {
                let rect = world.get::<Sprite>(id).unwrap().rect.unwrap();
                let delta = (rect.min - origin) * (TILE / 16.);
                let expected = if i == 3 { Vec2::Y } else { Vec2::NEG_X };
                assert!(
                    (delta - expected * distance).length() < 0.001,
                    "tick {tick}, tile {i}"
                );
                if i != 3 {
                    assert_eq!((rect.min.y, rect.max.y), (67., 73.));
                }
            }
            world
                .resource_mut::<Session>()
                .0
                .update(1. / 64., Point::default());
        }
    }

    #[test]
    fn cargo_centers_on_each_tread_and_disappears_in_turns() {
        let mut game = Game {
            player: Point(FEEDER.0, -1.),
            line: test_line(),
            ..simulation::test_game()
        };
        game.hotbar.add(Item::Wood, 1);
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game, None))
            .add_systems(Update, move_logs);
        let id = app
            .world_mut()
            .spawn((BeltLog(0), Transform::default(), Visibility::Hidden))
            .id();
        for i in 0..BELT_LEN {
            let dt = if i == 0 { 0.3125 } else { 0.625 };
            app.world_mut()
                .resource_mut::<Session>()
                .0
                .update(dt, Point::default());
            app.update();
            let world = app.world();
            if test_line().route.is_junction(i) {
                assert_eq!(world.get::<Visibility>(id), Some(&Visibility::Hidden));
                continue;
            }
            assert_eq!(world.get::<Visibility>(id), Some(&Visibility::Visible));
            let (base, t) = belt_tile(&test_line().route, &Handle::default(), i);
            let center = world.get::<Transform>(id).unwrap().translation;
            if let Some((strip_data, _, strip)) = arrow_strip(&base, t) {
                if strip_data.direction == Vec2::Y {
                    assert_eq!(center.x, strip.translation.x);
                    continue;
                }
                assert_eq!(center.y, strip.translation.y);
                assert!(center.y - BELT_LOG_SIZE * 6. / 16. >= t.translation.y - TILE * 2. / 16.);
            } else {
                assert_eq!(center.truncate(), t.translation.truncate());
            }
        }
    }

    #[test]
    fn the_axe_swings_onto_its_aim_mirrors_and_returns_to_rest() {
        let impact = IMPACT / SWING;
        for aim in [Vec2::X, Vec2::Y, -Vec2::Y, Vec2::new(3., 2.)] {
            let mirrored = Vec2::new(-aim.x, aim.y);
            let (angle, _) = axe_pose(impact, aim, false);
            let handle = Vec2::from_angle(angle).rotate(Vec2::Y);
            assert!((handle - aim.normalize()).length() < 0.001, "{aim}");
            for progress in [0., 0.2, impact, 0.6, 1.] {
                let (a, p) = axe_pose(progress, aim, false);
                let (b, q) = axe_pose(progress, mirrored, true);
                assert!((a + b).abs() < 0.001 && (p - q * Vec2::new(-1., 1.)).length() < 0.001);
            }
            let (angle, offset) = axe_pose(0., aim, false);
            let end = axe_pose(1., aim, false);
            assert!((end.0 - angle).abs() < 0.001 && (end.1 - offset).length() < 0.001);
        }
    }

    #[test]
    fn a_swing_holds_the_facing_against_the_movement_keys() {
        let mut game = simulation::test_game();
        game.hotbar.add(Item::Axe, 1);
        game.hotbar.equip(2);
        game.swing_at(Point(game.player.0 + 1., game.player.1));
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<gamepad::Stick>()
            .init_resource::<zoom::Zoom>()
            .insert_resource(Session(game, None))
            .add_systems(Update, draw);
        let world = app.world_mut();
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyA);
        let worker = world
            .spawn((Worker, Sprite::default(), Transform::default()))
            .id();
        let axe = world
            .spawn((
                HeldAxe,
                Sprite::default(),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        app.update();
        let flips = |app: &App| {
            let flip = |id| app.world().get::<Sprite>(id).unwrap().flip_x;
            (flip(worker), flip(axe))
        };
        assert_eq!(flips(&app), (false, true));
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .update(SWING, Point::default());
        app.update();
        assert_eq!(flips(&app), (true, false));
        assert_eq!(
            app.world().get::<Visibility>(axe),
            Some(&Visibility::Inherited)
        );
        app.world_mut().resource_mut::<Session>().0.hotbar.unequip();
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(axe),
            Some(&Visibility::Hidden)
        );
    }

    // The engine loses a change to a text while no text at all is in view.
    #[cfg(debug_assertions)]
    #[test]
    fn counters_that_change_out_of_view_are_drawn_anew() {
        use bevy::text::TextLayoutInfo;
        use dev::stage::{FRAME, Stage};
        let mut game = simulation::test_game();
        assert!(game.place(Target::Stove, Point(0., 3.)));
        let mut stage = Stage::new(game, false).unwrap();
        let drawn = |stage: &mut Stage, count: u32| {
            let g = &mut stage.app().world_mut().resource_mut::<Session>().0;
            (g.line.stored, g.line.ready) = (count, count);
            (g.stove.wood, g.stove.ready) = (count, count);
            g.stove.mushrooms = 0;
            for _ in 0..5 {
                stage.frame(FRAME, vec![]);
            }
            let world = stage.app().world_mut();
            let mut labels = world.query::<(&Count, &TextLayoutInfo)>();
            let digits = labels.iter(world).map(|(_, text)| text.glyphs.len());
            let mut digits: Vec<usize> = digits.collect();
            digits.sort();
            digits
        };
        assert_eq!(drawn(&mut stage, 1), [1, 1, 1, 1, 1]);
        stage.app().world_mut().resource_mut::<Session>().0.player = Point(0., -20.);
        stage.frame(FRAME, vec![]);
        assert_eq!(drawn(&mut stage, 888), [1, 3, 3, 3, 3]);
    }

    #[test]
    fn sprites_and_counters_follow_delivery() {
        let mut game = Game {
            player: Point(FEEDER.0, -1.),
            line: test_line(),
            ..simulation::test_game()
        };
        game.hotbar.add(Item::Wood, 2);
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game, None))
            .add_systems(Update, (move_logs, counts));
        let log = app
            .world_mut()
            .spawn((BeltLog(0), Transform::default(), Visibility::Hidden))
            .id();
        let stored = app.world_mut().spawn(counter(Count::Stored, 0., 0.)).id();
        let ready = app.world_mut().spawn(counter(Count::Ready, 0., 0.)).id();
        app.update();
        assert_eq!(app.world().get::<Text2d>(stored).unwrap().0, "1");
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .update(1.25, Point::default());
        app.update();
        assert_eq!(app.world().get::<Text2d>(stored).unwrap().0, "0");
        // Check each tile boundary starting at the first junction.
        for expected in [
            Visibility::Hidden,
            Visibility::Visible,
            Visibility::Hidden,
            Visibility::Visible,
        ] {
            assert_eq!(*app.world().get::<Visibility>(log).unwrap(), expected);
            app.world_mut()
                .resource_mut::<Session>()
                .0
                .update(0.625, Point::default());
            app.update();
        }
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .update(7., Point::default());
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(log).unwrap(),
            Visibility::Hidden
        );
        assert_eq!(app.world().get::<Text2d>(ready).unwrap().0, "4");
    }
}
