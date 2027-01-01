mod placement;
mod simulation;
use bevy::prelude::*;
use simulation::{CYCLE, EDGE, Game, Point, Route, Target, noise};

const TILE: f32 = 48.;
// The lower rail shifts the horizontal tread two source pixels above center.
const TREAD_RISE: f32 = 2. * TILE / 16.;
// The visible log is 12 pixels high and the tread is 8 pixels high.
const BELT_LOG_SIZE: f32 = TILE * 8. / 12.;
// Leave room for a centered log on the tile adjacent to either machine.
const MACHINE_SIZE: f32 = 2. * TILE - BELT_LOG_SIZE;

#[derive(Resource)]
struct Session(Game);

#[derive(Component)]
struct Worker;
#[derive(Component)]
struct TreeSprite(usize);
#[derive(Component)]
struct Selector;
#[derive(Component)]
struct Progress;
#[derive(Component)]
struct BeltLog(usize);
#[derive(Component)]
struct ArrowStrip {
    source: Rect,
    direction: Vec2,
}
#[derive(Component)]
struct Inventory;
#[derive(Component, Clone, Copy)]
enum Count {
    Wood,
    Planks,
    Stored,
    Ready,
}

fn main() {
    App::new()
        .insert_resource(Session(Game::new()))
        .insert_resource(ClearColor(Color::srgb_u8(43, 74, 68)))
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Delve".into(),
                        resolution: (1152_f32, 720_f32).into(),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                play,
                follow,
                placement::drag_belt,
                draw,
                move_logs,
                animate_belt,
                counts,
            )
                .chain(),
        )
        .run();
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

fn block(w: f32, h: f32, rgb: u32) -> Sprite {
    Sprite::from_color(
        Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
        Vec2::new(w, h),
    )
}

fn counter(kind: Count, x: f32, y: f32) -> impl Bundle {
    (
        kind,
        Text2d::new("0"),
        TextFont {
            font_size: 20.,
            ..default()
        },
        Transform::from_xyz(x, y, 4.),
    )
}

fn stock_panel(commands: &mut Commands, town: &Handle<Image>, at: Vec3, items: &[Count]) -> Entity {
    let width = items.len() as f32 * 100.;
    commands
        .spawn((
            block(width + 2., 50., 0x302432),
            Transform::from_translation(at),
        ))
        .with_children(|c| {
            for (i, &item) in items.iter().enumerate() {
                let x = i as f32 * 100. - width / 2. + 50.;
                c.spawn((block(98., 44., 0x523e48), Transform::from_xyz(x, 0., 1.)));
                c.spawn(counter(item, x + 16., 0.));
                let icon = x - 26.;
                match item {
                    Count::Wood | Count::Stored => {
                        c.spawn((tile(town, 10, 8, 1, 36.), Transform::from_xyz(icon, 0., 2.)));
                    }
                    Count::Planks | Count::Ready => {
                        for i in 0..3 {
                            let y = 9. - i as f32 * 9.;
                            c.spawn((block(32., 10., 0x302432), Transform::from_xyz(icon, y, 2.)));
                            c.spawn((block(26., 6., 0xffbe70), Transform::from_xyz(icon, y, 3.)));
                        }
                    }
                }
            }
        })
        .id()
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, session: Res<Session>) {
    let town = assets.load("town.png");
    let factory = assets.load("factory.png");
    commands.spawn(Camera2d);
    for y in -EDGE..=EDGE {
        for x in -EDGE..=EDGE {
            let hash = noise(x, y);
            let (col, row) = if x.abs() <= 4 && y.abs() <= 1 {
                (
                    (1 + if x.abs() == 4 { x.signum() } else { 0 }) as u32,
                    (2 - y) as u32,
                )
            } else if x == 0 || y == 0 {
                (7, 3)
            } else {
                (
                    match hash % 41 {
                        0 => 2,
                        1..=7 => 1,
                        _ => 0,
                    },
                    0,
                )
            };
            commands.spawn((
                tile(&town, col, row, 1, TILE),
                Transform::from_xyz(x as f32 * TILE, y as f32 * TILE, -5.),
            ));
        }
    }
    for (i, t) in session.0.trees.iter().enumerate() {
        let p = pos(t.at);
        let gold = t.at.0 + t.at.1 > 10. || i % 7 == 2;
        commands.spawn((
            TreeSprite(i),
            tile(&town, if gold { 3 } else { 4 }, 0, 2, TILE),
            Transform::from_xyz(p.x, p.y + 23., 50. - t.at.1),
        ));
    }
    commands.spawn((Worker, tile(&factory, 0, 10, 1, 54.), Transform::default()));
    commands
        .spawn((
            Selector,
            Sprite::from_color(Color::NONE, Vec2::ONE),
            Transform::default(),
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
    let hud = stock_panel(
        &mut commands,
        &town,
        Vec3::ZERO,
        &[Count::Wood, Count::Planks],
    );
    commands.entity(hud).insert(Inventory).with_children(|c| {
        for slot in 0..2 {
            let x = slot as f32 * 68. - 71.;
            c.spawn((block(60., 60., 0x302432), Transform::from_xyz(x, -65., 1.)));
            c.spawn((
                tile(&factory, 3, 8 - slot, 1, 44.),
                Transform::from_xyz(x + 5., -65., 2.),
            ));
            c.spawn((
                Text2d::new((slot + 1).to_string()),
                TextFont {
                    font_size: 16.,
                    ..default()
                },
                Transform::from_xyz(x - 21., -47., 3.),
            ));
        }
    });
}

fn play(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, mut session: ResMut<Session>) {
    use KeyCode::*;
    let down = |a, b| {
        if keys.pressed(a) || keys.pressed(b) {
            1.
        } else {
            0.
        }
    };
    let axis = Point(
        down(KeyD, ArrowRight) - down(KeyA, ArrowLeft),
        down(KeyW, ArrowUp) - down(KeyS, ArrowDown),
    );
    session.0.update(time.delta_secs(), axis);
    if keys.just_pressed(KeyE) {
        session.0.interact();
    }
}

fn follow(
    session: Res<Session>,
    windows: Query<&Window>,
    mut camera: Query<&mut Transform, With<Camera2d>>,
    mut hud: Query<&mut Transform, (With<Inventory>, Without<Camera2d>)>,
) {
    let Ok(window) = windows.single() else { return };
    let half = Vec2::new(window.width(), window.height()) * 0.5;
    let limit = (Vec2::splat((EDGE as f32 + 0.5) * TILE) - half).max(Vec2::ZERO);
    let center = pos(session.0.player).clamp(-limit, limit).round();
    for mut t in &mut camera {
        t.translation = center.extend(t.translation.z);
    }
    for mut t in &mut hud {
        t.translation = (center + Vec2::new(122. - half.x, half.y - 46.))
            .round()
            .extend(200.);
    }
}

fn draw(
    session: Res<Session>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut worker: Query<(&mut Transform, &mut Sprite), With<Worker>>,
    mut trees: Query<(&TreeSprite, &mut Visibility)>,
    mut indicators: Query<
        (&mut Transform, &mut Visibility, Option<&Progress>),
        (
            Or<(With<Selector>, With<Progress>)>,
            Without<Worker>,
            Without<TreeSprite>,
        ),
    >,
) {
    use KeyCode::*;
    let g = &session.0;
    for (mut t, mut sprite) in &mut worker {
        let mut p = pos(g.player);
        if keys.any_pressed([
            KeyA, KeyD, KeyW, KeyS, ArrowLeft, ArrowRight, ArrowUp, ArrowDown,
        ]) {
            p.y += (time.elapsed_secs() * 14.).sin().abs() * 4.;
        }
        if keys.any_pressed([KeyA, ArrowLeft]) {
            sprite.flip_x = true;
        }
        if keys.any_pressed([KeyD, ArrowRight]) {
            sprite.flip_x = false;
        }
        t.translation = p.round().extend(50.5 - g.player.1);
    }
    for (tree, mut visible) in &mut trees {
        *visible = if g.trees[tree.0].cooldown > 0. {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
    for (mut t, mut visible, progress) in &mut indicators {
        if progress.is_some() {
            let fraction = g.line.elapsed / CYCLE;
            t.scale.x = fraction;
            t.translation = Vec3::new((fraction - 1.) * 48., -28., 1.);
            *visible = if fraction > 0. {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        } else {
            let p = match g.target() {
                Some(Target::Tree(i)) => pos(g.trees[i].at) + Vec2::Y * 23.,
                Some(Target::Feeder) => pos(g.machines[0].unwrap()) + Vec2::Y * 9.,
                Some(Target::Mill) => pos(g.machines[1].unwrap()) + Vec2::Y * 9.,
                None => {
                    *visible = Visibility::Hidden;
                    continue;
                }
            };
            *visible = Visibility::Visible;
            t.translation = p.extend(90.);
        }
    }
}

fn counts(session: Res<Session>, mut labels: Query<(&Count, &mut Text2d)>) {
    let g = &session.0;
    for (kind, mut label) in &mut labels {
        let value = match kind {
            Count::Wood => g.wood,
            Count::Planks => g.planks,
            Count::Stored => g.line.stored,
            Count::Ready => g.line.ready,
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
    sprite.flip_x = heading == std::f32::consts::PI;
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
    fn arrows_track_log_distance_on_both_axes() {
        let mut game = Game {
            player: Point(FEEDER.0, -1.),
            wood: 1,
            line: test_line(),
            ..simulation::test_game()
        };
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game))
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
            wood: 1,
            line: test_line(),
            ..simulation::test_game()
        };
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game))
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
    fn sprites_and_counters_follow_delivery() {
        let mut game = Game {
            player: Point(FEEDER.0, -1.),
            wood: 2,
            line: test_line(),
            ..simulation::test_game()
        };
        game.interact();
        let mut app = App::new();
        app.insert_resource(Session(game))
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
