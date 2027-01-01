use super::*;

#[derive(Component)]
pub struct Installed;

#[derive(Default)]
pub struct Drag {
    slot: Option<usize>,
    ghost: Option<(Point, bool)>,
    endpoints: [Point; 2],
    path: Vec<Point>,
    preview: Vec<Entity>,
}

fn machine_at(world: Vec2, endpoints: [Point; 2]) -> Option<Point> {
    endpoints
        .into_iter()
        .find(|&at| (world - pos(at) - Vec2::Y * 9.).abs().max_element() <= MACHINE_SIZE / 2.)
}

// Fill skipped cells during fast drags, and erase the tail when retracing.
fn extend(path: &mut Vec<Point>, goal: Point, endpoints: [Point; 2]) {
    if let Some(i) = path.iter().position(|&p| p == goal) {
        path.truncate(i + 1);
        return;
    }
    let mut at = *path.last().unwrap();
    let horizontal = (goal.0 - at.0).abs() >= (goal.1 - at.1).abs();
    while at != goal {
        if at.0 != goal.0 && (horizontal || at.1 == goal.1) {
            at.0 += (goal.0 - at.0).signum();
        } else {
            at.1 += (goal.1 - at.1).signum();
        }
        if let Some(i) = path.iter().position(|&p| p == at) {
            path.truncate(i + 1);
        } else {
            path.push(at);
        }
        if endpoints.contains(&at) {
            break;
        }
    }
}

impl Drag {
    fn clear(&mut self, commands: &mut Commands) {
        self.ghost = None;
        for id in self.preview.drain(..) {
            commands.entity(id).despawn();
        }
    }

    fn destination(&self) -> Point {
        if self.path[0] == self.endpoints[0] {
            self.endpoints[1]
        } else {
            self.endpoints[0]
        }
    }

    fn route(&self) -> Route {
        let mut points = self.path.clone();
        // A temporary endpoint gives the last preview tile its heading.
        if points.len() > 1 && points.last() != Some(&self.destination()) {
            let b = points[points.len() - 1];
            let a = points[points.len() - 2];
            points.push(Point(2. * b.0 - a.0, 2. * b.1 - a.1));
        }
        if points.first() == Some(&self.endpoints[1]) {
            points.reverse();
        }
        Route(points)
    }

    fn preview(&mut self, commands: &mut Commands, game: &Game, factory: &Handle<Image>) {
        self.clear(commands);
        let route = self.route();
        let complete = self.path.last() == Some(&self.destination());
        let blocked = self.path.iter().any(|&p| !game.allows_belt(p));
        let color = if blocked {
            Color::srgba(1., 0.28, 0.22, 0.9)
        } else if complete {
            Color::srgba(0.55, 1., 0.65, 0.95)
        } else {
            Color::srgba(0.65, 0.95, 1., 0.8)
        };
        for i in 0..route.len() {
            let (mut sprite, mut t) = belt_tile(&route, factory, i);
            t.translation.z = 110.;
            sprite.color = color;
            self.preview.push(commands.spawn((sprite, t)).id());
        }
        let center = pos(self.destination()) + Vec2::Y * 9.;
        for side in [-1., 1.] {
            for axis in [Vec2::X, Vec2::Y] {
                let size = axis * 3. + axis.perp().abs() * 72.;
                let t = Transform::from_translation((center + axis * side * 35.).extend(111.));
                self.preview
                    .push(commands.spawn((Sprite::from_color(color, size), t)).id());
            }
        }
    }
}

fn panel_position(at: Point, route: &Route) -> Vec2 {
    let offsets = [
        Vec2::new(0., 88.),
        Vec2::new(0., -74.),
        Vec2::new(-104., 9.),
        Vec2::new(104., 9.),
    ];
    offsets
        .into_iter()
        .map(|offset| pos(at) + offset)
        .min_by_key(|&center| {
            route
                .0
                .iter()
                .filter(|&&tile| {
                    let d = (pos(tile) - center).abs();
                    d.x < 75. && d.y < 56.
                })
                .count()
        })
        .unwrap()
}

pub fn drag_belt(
    mut commands: Commands,
    mut drag: Local<Drag>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    installed: Query<Entity, With<Installed>>,
    assets: Res<AssetServer>,
) {
    let left = MouseButton::Left;
    let Ok(window) = windows.single() else { return };
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    if !window.focused
        || keys.just_pressed(KeyCode::Escape)
        || mouse.just_pressed(MouseButton::Right)
    {
        drag.clear(&mut commands);
        drag.path.clear();
        drag.slot = None;
        return;
    }
    let cursor = window.cursor_position();
    let clicked = cursor.filter(|_| mouse.just_pressed(left)).and_then(|p| {
        (0..2).find(|&slot| {
            (p - Vec2::new(51. + 68. * slot as f32, 111.))
                .abs()
                .max_element()
                <= 30.
        })
    });
    let selected = [KeyCode::Digit1, KeyCode::Digit2]
        .iter()
        .position(|&k| keys.just_pressed(k))
        .or(clicked);
    if let Some(slot) = selected {
        drag.clear(&mut commands);
        drag.path.clear();
        drag.slot = Some(slot);
    }
    if drag.path.is_empty() && drag.slot.is_none() && !mouse.just_pressed(left) {
        return;
    }
    let world = cursor.and_then(|p| camera.viewport_to_world_2d(transform, p).ok());
    let factory = assets.load("factory.png");
    if let Some(slot) = drag.slot {
        let Some(p) = world.filter(|_| !cursor.is_some_and(|p| p.x < 226. && p.y < 144.)) else {
            drag.clear(&mut commands);
            return;
        };
        let grid = (p / TILE).round();
        let at = Point(grid.x, grid.y);
        if mouse.just_pressed(left) && clicked.is_none() && session.0.place(slot, at) {
            drag.clear(&mut commands);
            drag.slot = None;
            rebuild(&mut commands, &session.0, &installed, &assets);
        } else {
            let valid = session.0.can_place(slot, at);
            if drag.ghost == Some((at, valid)) {
                return;
            }
            drag.clear(&mut commands);
            drag.ghost = Some((at, valid));
            let mut ghost = tile(&factory, 3, 8 - slot as u32, 1, MACHINE_SIZE);
            ghost.color = if valid {
                Color::srgba(0.65, 1., 0.75, 0.8)
            } else {
                Color::srgba(1., 0.25, 0.2, 0.8)
            };
            let t = Transform::from_translation((pos(at) + Vec2::Y * 9.).extend(110.));
            drag.preview.push(commands.spawn((ghost, t)).id());
        }
        return;
    }
    if !mouse.pressed(left) && !mouse.just_released(left) {
        drag.clear(&mut commands);
        drag.path.clear();
        return;
    }
    let Some(endpoints) = session.0.endpoints() else {
        return;
    };
    drag.endpoints = endpoints;
    let hit = world.and_then(|p| machine_at(p, endpoints));
    if mouse.just_pressed(left) {
        let Some(start) = hit else { return };
        drag.path = vec![start];
        drag.preview(&mut commands, &session.0, &factory);
    }
    if drag.path.is_empty() {
        return;
    }
    if let Some(p) = world {
        let grid = (p / TILE)
            .round()
            .clamp(Vec2::splat(-EDGE as f32), Vec2::splat(EDGE as f32));
        let goal = hit.unwrap_or(Point(grid.x, grid.y));
        if drag.path.last() != Some(&goal) {
            if drag.path.last() == Some(&drag.destination()) {
                drag.path.pop();
            }
            extend(&mut drag.path, goal, endpoints);
            drag.preview(&mut commands, &session.0, &factory);
        }
    }
    if !mouse.just_released(left) {
        return;
    }
    drag.clear(&mut commands);
    let complete = hit == Some(drag.destination()) && drag.path.last() == Some(&drag.destination());
    let route = drag.route();
    drag.path.clear();
    if !complete || route == session.0.line.route || !session.0.connect(route) {
        return;
    }
    rebuild(&mut commands, &session.0, &installed, &assets);
}

fn rebuild(
    commands: &mut Commands,
    game: &Game,
    installed: &Query<Entity, With<Installed>>,
    assets: &AssetServer,
) {
    for entity in installed {
        commands.entity(entity).despawn();
    }
    let town = assets.load("town.png");
    let factory = assets.load("factory.png");
    let route = &game.line.route;
    let mut occupied = route.clone();
    occupied.0.extend(game.machines.iter().flatten().copied());
    for (slot, &machine) in game.machines.iter().enumerate() {
        let Some(at) = machine else { continue };
        let center = pos(at);
        let icon = if slot == 0 {
            tile(&town, 10, 8, 1, 34.)
        } else {
            tile(&factory, 6, 9, 1, 32.)
        };
        commands
            .spawn((
                Installed,
                tile(&factory, 3, 8 - slot as u32, 1, MACHINE_SIZE),
                Transform::from_translation((center + Vec2::Y * 9.).extend(50.)),
            ))
            .with_children(|c| {
                c.spawn((icon, Transform::from_xyz(0., 10., 1.)));
            });
        let count = if slot == 0 {
            Count::Stored
        } else {
            Count::Ready
        };
        let panel = stock_panel(
            commands,
            &town,
            panel_position(at, &occupied).extend(100.),
            &[count],
        );
        commands.entity(panel).insert(Installed);
        if slot == 1 {
            commands.entity(panel).with_children(|c| {
                c.spawn((block(102., 7., 0x302432), Transform::from_xyz(0., -28., 0.)));
                c.spawn((Progress, block(96., 4., 0xffc653), Transform::default()));
            });
        }
    }
    for i in 0..route.len() {
        let (sprite, t) = belt_tile(route, &factory, i);
        if let Some(strip) = arrow_strip(&sprite, t) {
            commands.spawn((Installed, strip));
        }
        commands.spawn((Installed, sprite, t));
        commands.spawn((
            Installed,
            BeltLog(i),
            tile(&town, 10, 8, 1, BELT_LOG_SIZE),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::camera::{ManualTextureViews, camera_system};
    use bevy::window::{PrimaryWindow, WindowCreated, WindowResized, WindowScaleFactorChanged};
    use simulation::{FEEDER, MACHINE};

    #[test]
    fn drag_preview_commit_cancel_and_reverse() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<ManualTextureViews>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Session(Game::new()))
            .add_event::<WindowCreated>()
            .add_event::<WindowResized>()
            .add_event::<WindowScaleFactorChanged>()
            .add_systems(
                Update,
                (camera_system, drag_belt, move_logs, animate_belt).chain(),
            );
        let window = app
            .world_mut()
            .spawn((
                Window {
                    focused: true,
                    resolution: (800_f32, 600_f32).into(),
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        app.world_mut().spawn(Camera2d);
        let step = |app: &mut App, p: Point, pressed: bool| {
            let world = app.world_mut();
            let cursor = Vec2::new(400., 300.) + pos(p) * Vec2::new(1., -1.);
            world
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(cursor));
            let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
            if pressed {
                mouse.press(MouseButton::Left);
            } else {
                mouse.release(MouseButton::Left);
            }
            app.update();
        };
        for (key, at) in [(KeyCode::Digit1, FEEDER), (KeyCode::Digit2, MACHINE)] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            step(&mut app, at, false);
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            step(&mut app, at, true);
            step(&mut app, at, false);
        }
        assert_eq!(
            app.world().resource::<Session>().0.endpoints(),
            Some([FEEDER, MACHINE])
        );
        step(&mut app, FEEDER, true);
        step(&mut app, Point(0., 0.), true);
        step(&mut app, Point(0., 2.), true);
        assert!(app.world().resource::<Session>().0.line.route.0.is_empty());
        step(&mut app, MACHINE, false);
        assert_eq!(
            app.world().resource::<Session>().0.line.route,
            simulation::test_line().route
        );
        step(&mut app, MACHINE, true);
        step(&mut app, Point(1., 2.), false);
        assert_eq!(
            app.world().resource::<Session>().0.line.route,
            simulation::test_line().route
        );
        step(&mut app, MACHINE, true);
        step(&mut app, Point(3., -1.), true);
        step(&mut app, Point(-3., -1.), true);
        step(&mut app, FEEDER, false);
        let w = app.world_mut();
        let route = &w.resource::<Session>().0.line.route;
        assert_eq!(route.len(), 9);
        assert_eq!(route.0[0], FEEDER);
        assert_eq!(w.query::<&BeltLog>().iter(w).count(), 9);
        // Click the feeder icon, then relocate it. The old belt must disappear.
        let icon = Point((51. - 400.) / TILE, (300. - 111.) / TILE);
        step(&mut app, icon, true);
        step(&mut app, icon, false);
        step(&mut app, Point(-4., 0.), true);
        let w = app.world_mut();
        assert_eq!(w.resource::<Session>().0.machines[0], Some(Point(-4., 0.)));
        assert_eq!(w.query::<&BeltLog>().iter(w).count(), 0);
    }

    #[test]
    fn fast_reverse_drag_places_a_corner_and_moves_the_counter() {
        let mut drag = Drag {
            endpoints: [FEEDER, MACHINE],
            path: vec![MACHINE],
            ..default()
        };
        extend(&mut drag.path, FEEDER, drag.endpoints);
        let route = drag.route();
        assert_eq!(route.len(), 7);
        assert!(route.is_junction(1));
        assert!(panel_position(FEEDER, &route).y < 0.);
    }

    #[test]
    fn retracing_removes_a_detour_and_live_trees_block_placement() {
        let mut drag = Drag {
            endpoints: [FEEDER, MACHINE],
            path: vec![FEEDER],
            ..default()
        };
        for p in [Point(-3., -2.), Point(3., -2.), MACHINE] {
            extend(&mut drag.path, p, drag.endpoints);
        }
        let mut game = simulation::test_game();
        game.player = Point(0., -4.);
        assert!(!game.connect(drag.route()));
        extend(&mut drag.path, Point(-3., -2.), drag.endpoints);
        assert_eq!(drag.path.len(), 3);
        game.trees[0].cooldown = 1.;
        extend(&mut drag.path, Point(3., -2.), drag.endpoints);
        extend(&mut drag.path, MACHINE, drag.endpoints);
        assert!(game.connect(drag.route()));
        game.update(5., Point::default());
        assert!(game.trees[0].cooldown > 0.);
    }
}
