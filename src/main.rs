mod catalog;
mod crafting;
mod cursor;
#[cfg(debug_assertions)]
mod dev;
mod enemies;
mod enemy_sprites;
mod factory;
mod forage;
mod gamepad;
mod ground;
mod hotbar;
mod hud;
mod loot;
mod machines;
mod pause;
mod placement;
mod save;
mod simulation;
mod sound;
mod sources;
mod swing;
mod wind;
mod worn;
mod zoom;
use bevy::app::PluginGroupBuilder;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::input_focus::pointer_focus::PointerFocusPlugin;
use bevy::settings::SettingsPlugin;
use bevy::sprite::Anchor;
use bevy::{prelude::*, window::WindowResizeConstraints};
use catalog::{Item, Work};
use factory::{Belt, Route};
use simulation::{EDGE, Event, Game, IMPACT, Point, SAFE, SWING, Target, Workplace};

const TILE: f32 = 48.;
// The lower rail shifts the horizontal tread two source pixels above center.
const TREAD_RISE: f32 = 2. * TILE / 16.;
// What is on a belt is up to 12 pixels high and the tread is 8 pixels high.
const CARGO_SIZE: f32 = TILE * 8. / 12.;
// Leave room for centered cargo on the tile adjacent to either machine.
const MACHINE_SIZE: f32 = simulation::MACHINE_SPAN * TILE;
// The middle of a machine's sprite, from the middle of its tile.
const MACHINE_LIFT: Vec2 = Vec2::new(0., simulation::MACHINE_RISE * TILE);
const TOOL_SIZE: f32 = 42.;
const WORKER_SIZE: f32 = 54.;

// The second field is there only in the game a player keeps.
#[derive(Resource)]
struct Session(Game, Option<save::SaveFile>);

// One message for everything that happened in the rules, read by whatever reacts to it.
#[derive(Message)]
struct Happened(Event);

#[derive(Component)]
struct Worker;
// The tool in the hand, and which one the sprite shows.
#[derive(Component)]
struct HeldTool(Item);
type ToolOnly = (With<HeldTool>, Without<Worker>);
#[derive(Component, Clone, Copy)]
enum Selector {
    Swing,
    Interact,
}
// A place on a belt, both counted from the front, and what the sprite shows.
#[derive(Component)]
struct BeltCargo {
    belt: usize,
    index: usize,
    shown: Option<Item>,
}
#[derive(Component)]
struct ArrowStrip {
    belt: usize,
    source: Rect,
    direction: Vec2,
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
            min_width: hud::MIN_WINDOW.x,
            min_height: hud::MIN_WINDOW.y,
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
    app.add_plugins((cursor::plugin, sources::plugin, wind::plugin))
        .add_plugins((
            forage::plugin,
            machines::plugin,
            loot::plugin,
            enemy_sprites::plugin,
            swing::plugin,
            worn::plugin,
        ))
        .insert_resource(Session(game, None))
        .insert_resource(ClearColor(Color::srgb_u8(43, 74, 68)))
        .init_resource::<hud::ItemDrag>()
        .init_resource::<placement::Drag>()
        .init_resource::<crafting::Crafting>()
        .add_message::<Happened>()
        .add_plugins((sound::plugin, gamepad::plugin, pause::plugin, zoom::plugin))
        .init_resource::<placement::Drawn>()
        .add_systems(Startup, (setup, hud::spawn, crafting::spawn))
        .add_systems(
            Update,
            (
                crafting::keys.run_if(pause::playing),
                play.run_if(pause::playing),
                follow,
                hud::equip.run_if(pause::playing),
                placement::pointer.run_if(pause::playing),
                announce,
                placement::redraw,
                wield,
                draw.run_if(pause::playing),
                highlight.run_if(pause::playing),
                (move_cargo, dress_cargo),
                animate_belt,
                machines::panels,
                machines::counts,
                (hud::show, hud::gear, hud::hunger, hud::hearts, hud::curtain),
                (crafting::show, crafting::refresh).chain(),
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

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
    session: Res<Session>,
) {
    let factory = assets.load("factory.png");
    // Multisampling samples past the edge of a tile, which shows as dotted lines along a falling
    // tree and as seams between zoom levels.
    commands.spawn((Camera2d, Msaa::Off));
    ground::spawn(&mut commands, &mut images);
    for (i, source) in session.0.sources.iter().enumerate() {
        sources::spawn(&mut commands, i, source, &assets);
    }
    commands
        .spawn((
            Worker,
            tile(&factory, 0, 10, 1, WORKER_SIZE),
            Transform::default(),
        ))
        .with_children(|c| {
            worn::spawn_layers(c);
            c.spawn((
                HeldTool(Item::Axe),
                held_sprite(Item::Axe, &assets),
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
    mut crafting: ResMut<crafting::Crafting>,
    drag: Res<hud::ItemDrag>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) {
    let walk = walking(&keys, &stick);
    session.0.update(time.delta_secs(), Point(walk.x, walk.y));
    if keys.just_pressed(KeyCode::KeyE) {
        // What is under the cursor comes first.
        let aim = pointed(&drag, &crafting, &windows, &cameras);
        if !aim.is_some_and(|aim| session.0.harvest(aim)) {
            operate(&mut session.0, &mut crafting);
        }
    }
}

// What E does with the nearest machine in reach: a station shows its recipes, and any other is
// emptied and filled.
fn operate(game: &mut Game, crafting: &mut crafting::Crafting) {
    let nearest = game.target().and_then(|id| game.factory.get(id));
    let station = nearest.filter(|m| m.kind.spec().work == Work::Crafts);
    match station.map(|m| m.id) {
        Some(id) => crafting.toggle(Workplace::Machine(id)),
        None => game.interact(),
    }
}

// The spot in tile units under the cursor, while the cursor is on the world.
fn pointed(
    drag: &hud::ItemDrag,
    crafting: &crafting::Crafting,
    windows: &Query<&Window>,
    cameras: &Query<(&Camera, &GlobalTransform), With<Camera2d>>,
) -> Option<Point> {
    if drag.source().is_some() || drag.over_bar || crafting.covers {
        return None;
    }
    let (camera, transform) = cameras.single().ok()?;
    let world = placement::cursor_world(windows.single().ok()?, camera, transform)?;
    Some(Point(world.x / TILE, world.y / TILE))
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

fn held_sprite(tool: Item, assets: &AssetServer) -> Sprite {
    Sprite {
        custom_size: Some(Vec2::splat(TOOL_SIZE)),
        ..hud::icon_tile(tool, assets)
    }
}

// Puts the picture of another tool in the hand.
fn wield(
    session: Res<Session>,
    assets: Res<AssetServer>,
    mut tools: Query<(&mut HeldTool, &mut Sprite)>,
) {
    let held = session.0.hotbar.held().filter(|i| i.swings());
    let Some(tool) = held else { return };
    for (mut shown, mut sprite) in &mut tools {
        if shown.0 != tool {
            shown.0 = tool;
            *sprite = held_sprite(tool, &assets);
        }
    }
}

// The worker flashes red from a hit and blinks while nothing else hurts.
fn stung(g: &Game) -> Color {
    if g.hurt > 0. && g.safe > SAFE - 0.15 {
        Color::linear_rgb(5., 0.5, 0.5)
    } else if (g.safe * 7.).fract() > 0.5 {
        Color::WHITE.with_alpha(0.35)
    } else {
        Color::WHITE
    }
}

fn draw(
    session: Res<Session>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    stick: Res<gamepad::Stick>,
    zoom: Res<zoom::Zoom>,
    mut worker: Query<(&mut Transform, &mut Sprite), With<Worker>>,
    mut tool: Query<(&mut Transform, &mut Sprite, &mut Visibility), ToolOnly>,
) {
    let g = &session.0;
    let walk = walking(&keys, &stick);
    // Walking almost straight up or down keeps the facing.
    let sideways = walk.x.abs() > walk.length() / 4.;
    let held = g.hotbar.held().is_some_and(Item::swings);
    let swing = g.swing.as_ref().filter(|s| s.tool == g.hotbar.held());
    let aim = swing.map_or(Vec2::ZERO, |s| pos(s.aim) - pos(s.from));
    let swung = swing.map_or(0., |s| s.elapsed / SWING);
    let mut left = false;
    let color = stung(g);
    for (mut t, mut sprite) in &mut worker {
        sprite.color = color;
        let mut p = pos(g.player) + swing::lunge(swung, aim);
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
    let hits = swing.is_some_and(simulation::Swing::hits);
    let (angle, offset) = swing::tool_pose(swung, aim, left, hits);
    for (mut t, mut sprite, mut visible) in &mut tool {
        sprite.color = color;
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
}

fn highlight(
    session: Res<Session>,
    drag: Res<hud::ItemDrag>,
    crafting: Res<crafting::Crafting>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    mut selectors: Query<(&Selector, &mut Transform, &mut Visibility)>,
) {
    let g = &session.0;
    let aim = pointed(&drag, &crafting, &windows, &cameras);
    let swing_target = aim
        .and_then(|aim| placement::swing_aim(g, Vec2::new(aim.0, aim.1) * TILE))
        .and_then(|aim| g.target_at(aim));
    // One marker for what E will do: harvest the find under the cursor, or use a machine.
    let find = aim.and_then(|aim| g.find_at(aim));
    let over = |i: usize| {
        let source = &g.sources[i];
        pos(source.at) + Vec2::Y * source.kind.spec().rise * TILE
    };
    for (selector, mut t, mut visible) in &mut selectors {
        let p = match selector {
            Selector::Swing => swing_target.and_then(|target| match target {
                Target::Source(i) => Some(over(i)),
                Target::Machine(id) => g.factory.get(id).map(|m| pos(m.at) + MACHINE_LIFT),
            }),
            Selector::Interact => find.map(over).or_else(|| {
                let machine = g.target().and_then(|id| g.factory.get(id));
                machine.map(|m| pos(m.at) + MACHINE_LIFT)
            }),
        };
        let Some(p) = p else {
            *visible = Visibility::Hidden;
            continue;
        };
        *visible = Visibility::Visible;
        t.translation = p.extend(90.);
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
fn arrow_strip(
    belt: usize,
    base: &Sprite,
    mut transform: Transform,
) -> Option<(ArrowStrip, Sprite, Transform)> {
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
    Some((
        ArrowStrip {
            belt,
            source,
            direction,
        },
        sprite,
        transform,
    ))
}

fn animate_belt(session: Res<Session>, mut strips: Query<(&ArrowStrip, &mut Sprite)>) {
    // Two identical arrows per tile. Sample the atlas in world-pixel increments.
    let shift = |belt: &Belt| (belt.travel() * TILE).round() % (TILE / 2.) * 16. / TILE;
    let shifts: Vec<f32> = session.0.factory.belts.iter().map(shift).collect();
    for (strip, mut sprite) in &mut strips {
        let Some(shift) = shifts.get(strip.belt) else {
            continue;
        };
        let offset = strip.direction * shift;
        let rect = Rect::from_corners(strip.source.min + offset, strip.source.max + offset);
        if sprite.rect != Some(rect) {
            sprite.rect = Some(rect);
        }
    }
}

fn move_cargo(
    session: Res<Session>,
    mut cargo: Query<(&BeltCargo, &mut Transform, &mut Visibility)>,
) {
    for (cargo, mut t, mut visible) in &mut cargo {
        let belt = session.0.factory.belts.get(cargo.belt);
        if let Some((at, angle)) = belt.and_then(|b| b.visible_cargo_pose(cargo.index)) {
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

// Shows what each piece of cargo is.
fn dress_cargo(
    session: Res<Session>,
    assets: Res<AssetServer>,
    mut cargo: Query<(&mut BeltCargo, &mut Sprite)>,
) {
    for (mut place, mut sprite) in &mut cargo {
        let belt = session.0.factory.belts.get(place.belt);
        let cargo = belt.and_then(|b| b.cargo.get(place.index));
        if let Some(cargo) = cargo
            && place.shown != Some(cargo.item)
        {
            place.shown = Some(cargo.item);
            *sprite = Sprite {
                custom_size: Some(Vec2::splat(CARGO_SIZE)),
                ..hud::icon_tile(cargo.item, &assets)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use catalog::MachineKind;
    use factory::{BELT_LEN, test_route};
    use machines::{Amount, Count, counter};
    use simulation::test_line;

    const FRONT: BeltCargo = BeltCargo {
        belt: 0,
        index: 0,
        shown: None,
    };

    fn sheet(bytes: &[u8]) -> Image {
        use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
        Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::nearest(),
            default(),
        )
        .unwrap()
    }

    #[test]
    fn custom_tiles_use_whole_pixels_from_the_tiny_palette() {
        let decode = |bytes: &[u8]| sheet(bytes).try_into_dynamic().unwrap().into_rgba8();
        let town = decode(include_bytes!("../assets/town.png"));
        let factory = decode(include_bytes!("../assets/factory.png"));
        let palette: std::collections::HashSet<_> = town
            .pixels()
            .chain(factory.pixels())
            .filter(|pixel| pixel[3] == 255)
            .copied()
            .collect();
        let strip = decode(include_bytes!("../assets/delve.png"));
        let stew = decode(include_bytes!("../assets/stew.png"));
        assert_eq!(stew.dimensions(), (16, 16));
        assert_eq!(strip.height(), 16);
        assert!(strip.width() >= 12 * 16 && strip.width().is_multiple_of(16));
        for (name, image) in [("delve", strip), ("stew", stew)] {
            let mut used = vec![false; (image.width() / 16) as usize];
            for (x, y, pixel) in image.enumerate_pixels() {
                if pixel[3] != 0 {
                    assert!(palette.contains(pixel), "{name} ({x},{y}) {pixel:?}");
                    used[(x / 16) as usize] = true;
                }
            }
            assert!(used.iter().all(|&visible| visible), "empty tile in {name}");
        }
    }

    #[test]
    fn scrolling_treads_only_sample_the_two_arrow_colors() {
        let atlas = sheet(include_bytes!("../assets/factory.png"));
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
            let (strip, _, _) = arrow_strip(0, &base, Transform::default()).unwrap();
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
        let right = test_route();
        let left = Route(right.0.iter().map(|p| Point(-p.0, p.1)).collect());
        for i in 0..BELT_LEN {
            let (a, at) = belt_tile(&right, &Handle::default(), i);
            let (b, bt) = belt_tile(&left, &Handle::default(), i);
            let horizontal = !right.is_junction(i) && i != 3;
            assert_eq!((a.flip_x, b.flip_x), (false, horizontal), "tile {i}");
            assert_eq!((a.rect, a.flip_y), (b.rect, b.flip_y));
            assert_eq!(at.translation * Vec3::new(-1., 1., 1.), bt.translation);
            let (Some((a, a_sprite, at)), Some((b, b_sprite, bt))) =
                (arrow_strip(0, &a, at), arrow_strip(0, &b, bt))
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
        let mut game = test_line();
        game.hotbar.add(Item::Wood, 1);
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game, None))
            .add_systems(Update, animate_belt);
        let mut strips = vec![];
        for i in 0..BELT_LEN {
            let (base, t) = belt_tile(&test_route(), &Handle::default(), i);
            if let Some(strip) = arrow_strip(0, &base, t) {
                let origin = strip.0.source.min;
                strips.push((app.world_mut().spawn(strip).id(), origin, i));
            }
        }
        assert_eq!(strips.len(), 5);
        for tick in 0..=160 {
            app.update();
            let world = app.world_mut();
            let (p, _) = world.resource::<Session>().0.belt().cargo_pose(0).unwrap();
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
        let mut game = test_line();
        game.hotbar.add(Item::Wood, 1);
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game, None))
            .add_systems(Update, move_cargo);
        let id = app
            .world_mut()
            .spawn((FRONT, Transform::default(), Visibility::Hidden))
            .id();
        for i in 0..BELT_LEN {
            let dt = if i == 0 { 0.3125 } else { 0.625 };
            app.world_mut()
                .resource_mut::<Session>()
                .0
                .update(dt, Point::default());
            app.update();
            let world = app.world();
            if test_route().is_junction(i) {
                assert_eq!(world.get::<Visibility>(id), Some(&Visibility::Hidden));
                continue;
            }
            assert_eq!(world.get::<Visibility>(id), Some(&Visibility::Visible));
            let (base, t) = belt_tile(&test_route(), &Handle::default(), i);
            let center = world.get::<Transform>(id).unwrap().translation;
            if let Some((strip_data, _, strip)) = arrow_strip(0, &base, t) {
                if strip_data.direction == Vec2::Y {
                    assert_eq!(center.x, strip.translation.x);
                    continue;
                }
                assert_eq!(center.y, strip.translation.y);
                assert!(center.y - CARGO_SIZE * 6. / 16. >= t.translation.y - TILE * 2. / 16.);
            } else {
                assert_eq!(center.truncate(), t.translation.truncate());
            }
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
                HeldTool(Item::Axe),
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

    // Between two frames the panel, the flame and the hum of a working machine are all there.
    #[cfg(debug_assertions)]
    #[test]
    fn a_working_machine_can_vanish_while_it_is_drawn() {
        use dev::stage::{FRAME, Stage};
        let mut game = simulation::test_line();
        game.factory.machines[0].stock.add(Item::Wood, 6);
        game.factory.feed();
        assert!(game.set_up(MachineKind::Stove, Point(0., -6.)));
        let stove = &mut game.factory.machines[2];
        stove.stock.add(Item::Wood, 1);
        stove.stock.add(Item::Mushroom, 1);
        stove.start();
        let mut stage = Stage::new(game, false).unwrap();
        let shown = |stage: &mut Stage| {
            for _ in 0..200 {
                stage.frame(FRAME, vec![]);
            }
            let world = stage.app().world_mut();
            let panels = world.query::<&machines::Panel>().iter(world).count();
            let mut cargo = world.query::<&BeltCargo>();
            (panels, cargo.iter(world).count())
        };
        assert_eq!(shown(&mut stage), (3, BELT_LEN));
        let factory = |stage: &mut Stage, id| {
            let mut session = stage.app().world_mut().resource_mut::<Session>();
            assert!(session.0.factory.remove(id).is_some());
        };
        // The feeder, whose belt goes with it, and the working stove.
        factory(&mut stage, 0);
        factory(&mut stage, 2);
        assert_eq!(shown(&mut stage), (1, 0));
    }

    // The marker, the key and the drag go through the window as they do in a game.
    #[cfg(debug_assertions)]
    #[test]
    fn the_marker_and_the_key_go_to_the_find_under_the_cursor() {
        use catalog::SourceKind;
        use dev::input::Input;
        use dev::stage::{FRAME, Stage};
        use simulation::MACHINE;
        let mut game = simulation::test_game();
        game.player = Point(MACHINE.0, MACHINE.1 - 1.);
        let at = Point(MACHINE.0 - 1., MACHINE.1);
        game.put(SourceKind::Mushroom, at.0 as i32, at.1 as i32);
        game.hotbar.add(Item::Wood, 1);
        let find = game.sources.len() - 1;
        let mut stage = Stage::new(game, false).unwrap();
        // Where E says it will act.
        let marked = |stage: &mut Stage| {
            let world = stage.app().world_mut();
            let mut selectors = world.query::<(&Selector, &Transform, &Visibility)>();
            let shown = selectors.iter(world).find_map(|(selector, t, visible)| {
                let uses = matches!(selector, Selector::Interact);
                (uses && *visible == Visibility::Visible).then(|| t.translation.truncate())
            });
            shown.unwrap() / TILE
        };
        let machine = MACHINE_LIFT / TILE + Vec2::new(MACHINE.0, MACHINE.1);
        let point = |stage: &mut Stage, at: Vec2| {
            stage.frame(FRAME, vec![Input::Cursor(Some(at))]);
            stage.frame(FRAME, vec![]);
        };
        stage.frame(FRAME, vec![]);
        assert_eq!(marked(&mut stage), machine);
        let spot = stage.screen(at).unwrap();
        point(&mut stage, spot);
        assert_eq!(marked(&mut stage), Vec2::new(at.0, at.1));

        // While an item is on the cursor it harvests nothing.
        let slot = stage.slot(0);
        point(&mut stage, slot);
        stage.frame(FRAME, vec![Input::Button(MouseButton::Left, true)]);
        point(&mut stage, spot);
        assert_eq!(marked(&mut stage), machine);
        stage.frame(FRAME, vec![Input::Key(KeyCode::KeyE, true)]);
        assert!(stage.game().sources[find].stands());
        stage.frame(
            FRAME,
            vec![
                Input::Key(KeyCode::KeyE, false),
                Input::Button(MouseButton::Left, false),
            ],
        );
        point(&mut stage, spot);
        stage.frame(FRAME, vec![Input::Key(KeyCode::KeyE, true)]);
        assert!(!stage.game().sources[find].stands());
        stage.frame(FRAME, vec![]);
        assert_eq!(marked(&mut stage), machine);
    }

    // The engine loses a change to a text while no text at all is in view.
    #[cfg(debug_assertions)]
    #[test]
    fn counters_that_change_out_of_view_are_drawn_anew() {
        use bevy::text::TextLayoutInfo;
        use dev::stage::{FRAME, Stage};
        let mut game = simulation::test_game();
        assert!(game.set_up(MachineKind::Stove, Point(0., 3.)));
        let mut stage = Stage::new(game, false).unwrap();
        let drawn = |stage: &mut Stage, count: u32| {
            let g = &mut stage.app().world_mut().resource_mut::<Session>().0;
            for machine in &mut g.factory.machines {
                machine.ready = default();
                for recipe in machine.kind.spec().recipes {
                    machine.ready.add(recipe.output.0, count);
                }
                machine.stock = default();
                // The stove's other two slots keep their single digit.
                if machine.kind.accepts(Item::Wood) {
                    machine.stock.add(Item::Wood, count);
                }
            }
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
        assert_eq!(drawn(&mut stage, 1), [1; 8]);
        stage.app().world_mut().resource_mut::<Session>().0.player = Point(0., -20.);
        stage.frame(FRAME, vec![]);
        assert_eq!(drawn(&mut stage, 888), [1, 1, 3, 3, 3, 3, 3, 3]);
    }

    #[test]
    fn sprites_and_counters_follow_delivery() {
        let mut game = test_line();
        game.hotbar.add(Item::Wood, 2);
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game, None))
            .add_systems(Update, (move_cargo, machines::counts));
        let log = app
            .world_mut()
            .spawn((FRONT, Transform::default(), Visibility::Hidden))
            .id();
        let count = |machine, of| Count { machine, of };
        let stored = app
            .world_mut()
            .spawn(counter(count(0, Amount::Stock(Item::Wood)), 0.))
            .id();
        let ready = app
            .world_mut()
            .spawn(counter(count(1, Amount::Ready(Item::Planks)), 0.))
            .id();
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
