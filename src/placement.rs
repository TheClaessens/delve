use super::*;

#[derive(Component)]
pub struct Installed;

#[derive(Resource, Default)]
pub struct Drag {
    // Machine, cell and validity of the placement ghost.
    ghost: Option<(Target, Point, bool)>,
    endpoints: [Point; 2],
    path: Vec<Point>,
    preview: Vec<Entity>,
}

fn machine_of(item: Item) -> Option<Target> {
    match item {
        Item::Feeder => Some(Target::Feeder),
        Item::Mill => Some(Target::Mill),
        Item::Stove => Some(Target::Stove),
        Item::Axe | Item::Wood | Item::Planks | Item::Mushroom | Item::Stew => None,
    }
}

// The three machines differ in color, one below the other on the sheet.
fn machine_tile(machine: Target, factory: &Handle<Image>) -> Sprite {
    let (x, y) = match machine {
        Target::Feeder => (3, 8),
        Target::Mill => (3, 7),
        // With a mouth for the fire.
        Target::Stove => (4, 6),
    };
    tile(factory, x, y, 1, MACHINE_SIZE)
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
    // Whether Escape has something to cancel here: a belt drag or a held machine.
    pub fn can_cancel(&self, held: Option<Item>) -> bool {
        self.laying_belt() || held.and_then(machine_of).is_some()
    }

    // Whether the machine in the ghost can go where it is shown.
    pub fn ghost_valid(&self) -> Option<bool> {
        self.ghost.map(|(_, _, valid)| valid)
    }

    pub fn laying_belt(&self) -> bool {
        !self.path.is_empty()
    }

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

// `width` is that of the panel.
fn panel_position(at: Point, width: f32, occupied: &Route) -> Vec2 {
    let aside = 53. + width / 2.;
    let offsets = [
        Vec2::new(0., 88.),
        Vec2::new(0., -74.),
        Vec2::new(-aside, 9.),
        Vec2::new(aside, 9.),
    ];
    offsets
        .into_iter()
        .map(|offset| pos(at) + offset)
        .min_by_key(|&center| {
            occupied
                .0
                .iter()
                .filter(|&&tile| {
                    let d = (pos(tile) - center).abs();
                    d.x < 24. + width / 2. && d.y < 56.
                })
                .count()
        })
        .unwrap()
}

pub fn cursor_world(window: &Window, camera: &Camera, transform: &GlobalTransform) -> Option<Vec2> {
    camera
        .viewport_to_world_2d(transform, window.cursor_position()?)
        .ok()
}

// Where a click here would aim a swing. A connectable machine takes the click for its belt,
// unless the axe points at a tree drawn in front of it.
pub fn swing_aim(game: &Game, world: Vec2) -> Option<Point> {
    let aim = Point(world.x / TILE, world.y / TILE);
    let machine = game.endpoints().and_then(|ends| machine_at(world, ends));
    let in_front = |machine: Point| {
        game.hotbar.held() == Some(Item::Axe)
            && game
                .front_tree(aim)
                .is_some_and(|i| game.trees[i].at.1 <= machine.1)
    };
    machine.is_none_or(in_front).then_some(aim)
}

pub fn pointer(
    mut commands: Commands,
    mut drag: ResMut<Drag>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    item_drag: Res<hud::ItemDrag>,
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
    let machine = session.0.hotbar.held().and_then(machine_of);
    // An item on the cursor hides the ghost, and its cancel leaves the machine held.
    if item_drag.blocks_world() {
        drag.clear(&mut commands);
        drag.path.clear();
        return;
    }
    if !window.focused
        || keys.just_pressed(KeyCode::Escape)
        || mouse.just_pressed(MouseButton::Right)
    {
        drag.clear(&mut commands);
        drag.path.clear();
        if machine.is_some() {
            session.0.hotbar.unequip();
        }
        return;
    }
    let over_bar = item_drag.over_bar;
    let pressed = mouse.just_pressed(left) && !over_bar;
    // Equipping a machine ends a belt drag, and putting it away removes its ghost.
    if (machine.is_some() && !drag.path.is_empty()) || (machine.is_none() && drag.ghost.is_some()) {
        drag.clear(&mut commands);
        drag.path.clear();
    }
    if drag.path.is_empty() && machine.is_none() && !pressed {
        return;
    }
    let world = cursor_world(window, camera, transform);
    let factory = assets.load("factory.png");
    if let Some(slot) = machine {
        let Some(p) = world.filter(|_| !over_bar) else {
            drag.clear(&mut commands);
            return;
        };
        let grid = (p / TILE).round();
        let at = Point(grid.x, grid.y);
        if pressed && session.0.place(slot, at) {
            drag.clear(&mut commands);
            session.0.hotbar.unequip();
            rebuild(&mut commands, &session.0, &installed, &assets);
        } else {
            let valid = session.0.can_place(slot, at);
            if drag.ghost == Some((slot, at, valid)) {
                return;
            }
            drag.clear(&mut commands);
            drag.ghost = Some((slot, at, valid));
            let mut ghost = machine_tile(slot, &factory);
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
    if pressed && let Some(aim) = world.and_then(|p| swing_aim(&session.0, p)) {
        // Only the one that fits what is held does something.
        session.0.swing_at(aim);
        session.0.eat();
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
    if pressed {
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

// Draws the machines and belt of a game that starts with them in place.
pub fn restore(
    mut commands: Commands,
    session: Res<Session>,
    installed: Query<Entity, With<Installed>>,
    assets: Res<AssetServer>,
) {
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
    occupied.0.extend(game.standing().iter().flatten().copied());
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
                machine_tile([Target::Feeder, Target::Mill][slot], &factory),
                // Ordered by row with trees and the worker, and behind both on its own row.
                Transform::from_translation((center + Vec2::Y * 9.).extend(49.9 - at.1)),
            ))
            .with_children(|c| {
                c.spawn((icon, Transform::from_xyz(0., 10., 0.05)));
            });
        let count = if slot == 0 {
            Count::Stored
        } else {
            Count::Ready
        };
        let panel = stock_panel(
            commands,
            &town,
            panel_position(at, STOCK_WIDTH, &occupied).extend(100.),
            count,
        );
        commands.entity(panel).insert(Installed);
        if slot == 1 {
            commands.entity(panel).with_children(|c| {
                c.spawn((block(102., 7., 0x302432), Transform::from_xyz(0., -28., 0.)));
                c.spawn((Progress, block(96., 4., 0xffc653), Transform::default()));
            });
        }
    }
    if let Some(at) = game.stove.at {
        let machine = pos(at) + Vec2::Y * 9.;
        commands
            .spawn((
                Installed,
                machine_tile(Target::Stove, &factory),
                Transform::from_translation(machine.extend(49.9 - at.1)),
            ))
            .with_children(stove::flame);
        let p = panel_position(at, stove::PANEL_WIDTH, &occupied);
        let panel = stove::panel(commands, assets, p.extend(100.));
        commands.entity(panel).insert(Installed);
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
    use simulation::{FEEDER, MACHINE};

    // An 800x600 window with the camera on the map origin.
    fn app() -> (App, Entity) {
        let (mut app, window) = hud::tests::app();
        app.init_resource::<Drag>().add_systems(
            Update,
            (hud::equip, pointer, move_logs, animate_belt).chain(),
        );
        (app, window)
    }

    // Move the cursor to a world position and run a frame.
    fn step(app: &mut App, window: Entity, p: Point, pressed: bool) {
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
    }

    fn tap(app: &mut App, window: Entity, p: Point, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        step(app, window, p, false);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    // The world position under the middle of a hotbar slot.
    fn bar(slot: usize) -> Point {
        Point((slot as f32 * 68. - 272.) / TILE, -258. / TILE)
    }

    fn game(app: &App) -> &Game {
        &app.world().resource::<Session>().0
    }

    fn sprites(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&Sprite>().iter(world).count()
    }

    #[test]
    fn placing_unequips_so_a_later_click_moves_nothing() {
        let (mut app, window) = app();
        tap(&mut app, window, FEEDER, KeyCode::Digit1);
        assert_eq!(sprites(&mut app), 1);
        // An invalid cell keeps the machine held.
        let player = game(&app).player;
        step(&mut app, window, player, true);
        step(&mut app, window, player, false);
        assert_eq!(game(&app).hotbar.held(), Some(Item::Feeder));
        step(&mut app, window, FEEDER, true);
        assert_eq!(game(&app).hotbar.held(), None);
        assert_eq!(game(&app).machines[0], Some(FEEDER));
        step(&mut app, window, FEEDER, false);
        step(&mut app, window, Point(0., 0.), true);
        assert_eq!(game(&app).machines[0], Some(FEEDER));
    }

    #[test]
    fn the_ghost_follows_the_held_machine() {
        let (mut app, window) = app();
        let ghost = |app: &mut App| {
            let world = app.world_mut();
            let sprites: Vec<_> = world.query::<&Sprite>().iter(world).collect();
            assert!(sprites.len() <= 1);
            sprites.first().map(|s| s.rect.unwrap().min.y)
        };
        tap(&mut app, window, FEEDER, KeyCode::Digit1);
        assert_eq!(ghost(&mut app), Some(128.));
        tap(&mut app, window, FEEDER, KeyCode::Digit2);
        assert_eq!(ghost(&mut app), Some(112.));
        step(&mut app, window, bar(4), false);
        assert_eq!(ghost(&mut app), None);
        step(&mut app, window, FEEDER, false);
        assert_eq!(ghost(&mut app), Some(112.));
        tap(&mut app, window, FEEDER, KeyCode::Digit3);
        assert_eq!(ghost(&mut app), None);
    }

    #[test]
    fn escape_right_click_and_focus_loss_stow_only_machines() {
        let (mut app, window) = app();
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .hotbar
            .add(Item::Axe, 1);
        for (digit, item) in [(KeyCode::Digit1, None), (KeyCode::Digit3, Some(Item::Axe))] {
            tap(&mut app, window, FEEDER, digit);
            tap(&mut app, window, FEEDER, KeyCode::Escape);
            assert_eq!(game(&app).hotbar.held(), item);

            tap(&mut app, window, FEEDER, digit);
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Right);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .reset_all();
            assert_eq!(game(&app).hotbar.held(), item);

            tap(&mut app, window, FEEDER, digit);
            app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
            step(&mut app, window, FEEDER, false);
            app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
            assert_eq!(game(&app).hotbar.held(), item);
            assert_eq!(sprites(&mut app), 0);
        }
    }

    #[test]
    fn the_bar_shields_the_world_and_equipping_a_machine_ends_a_drag() {
        let (mut app, window) = app();
        // A feeder hidden behind the first slot.
        let under = Point(-6., -5.);
        app.world_mut().resource_mut::<Session>().0.machines = [Some(under), Some(MACHINE)];
        let press = Point(bar(0).0 + 0.25, bar(0).1 + 0.375);
        assert!(machine_at(pos(press), [under, MACHINE]).is_some());
        step(&mut app, window, press, true);
        assert_eq!(sprites(&mut app), 0);
        step(&mut app, window, press, false);
        assert_eq!(game(&app).hotbar.held(), Some(Item::Feeder));
        tap(&mut app, window, press, KeyCode::Escape);
        // A drag that started in the world may pass over the bar.
        step(&mut app, window, MACHINE, true);
        step(&mut app, window, bar(3), true);
        assert!(sprites(&mut app) > 0);
        tap(&mut app, window, FEEDER, KeyCode::Digit2);
        assert_eq!(sprites(&mut app), 1);
        assert_eq!(game(&app).machines[1], Some(MACHINE));
    }

    fn equipped_and_items(app: &App) -> (Option<usize>, [Option<Item>; 3]) {
        let h = &game(app).hotbar;
        (h.equipped, [0, 1, 2].map(|i| h.slots[i].map(|s| s.item)))
    }

    const START: [Option<Item>; 3] = [Some(Item::Feeder), Some(Item::Mill), None];

    fn near(p: Point, pixels: f32) -> Point {
        Point(p.0 + pixels / TILE, p.1)
    }

    #[test]
    fn a_wobble_is_a_click_and_a_drag_swaps_without_equipping() {
        let (mut app, window) = app();
        // A few pixels, even from the edge of a slot into the gap.
        for (from, to) in [
            (bar(1), near(bar(1), 4.)),
            (near(bar(0), 28.), near(bar(0), 33.)),
        ] {
            app.world_mut().resource_mut::<Session>().0.hotbar.unequip();
            step(&mut app, window, from, true);
            step(&mut app, window, to, true);
            step(&mut app, window, to, false);
            assert!(game(&app).hotbar.held().is_some());
        }
        tap(&mut app, window, FEEDER, KeyCode::Escape);
        step(&mut app, window, bar(0), true);
        step(&mut app, window, bar(2), true);
        step(&mut app, window, bar(2), false);
        assert_eq!(
            equipped_and_items(&app),
            (None, [None, Some(Item::Mill), Some(Item::Feeder)])
        );
        // The held item stays held where it lands.
        tap(&mut app, window, FEEDER, KeyCode::Digit2);
        step(&mut app, window, bar(1), true);
        step(&mut app, window, bar(0), true);
        step(&mut app, window, bar(0), false);
        assert_eq!(game(&app).hotbar.equipped, Some(0));
        assert_eq!(game(&app).hotbar.held(), Some(Item::Mill));
    }

    #[test]
    fn a_drag_released_elsewhere_changes_nothing_and_never_acts_on_the_world() {
        let (mut app, window) = app();
        app.add_systems(Update, highlight.after(pointer));
        let highlight = app
            .world_mut()
            .spawn((Selector::Swing, Transform::default(), Visibility::Hidden))
            .id();
        arm(&mut app, window);
        app.world_mut().resource_mut::<Session>().0.machines = [Some(FEEDER), Some(MACHINE)];
        let before = equipped_and_items(&app);
        // Over a tree, over a connectable machine, between slots and back on its own slot.
        let gap = near(bar(1), 34.);
        for end in [Point(-2., -1.), FEEDER, gap, bar(0)] {
            step(&mut app, window, bar(0), true);
            step(&mut app, window, Point(-2., -1.), true);
            assert_eq!(
                app.world().get::<Visibility>(highlight),
                Some(&Visibility::Hidden)
            );
            step(&mut app, window, end, true);
            step(&mut app, window, end, false);
            assert_eq!(equipped_and_items(&app), before);
        }
        assert!(game(&app).swing.is_none());
        assert_eq!(sprites(&mut app), 0);
    }

    #[test]
    fn cancelling_a_drag_keeps_the_machine_held() {
        let (mut app, window) = app();
        let world_point = Point(-4., 2.);
        for cancel in 0..3 {
            tap(&mut app, window, world_point, KeyCode::Digit2);
            assert_eq!(sprites(&mut app), 1);
            step(&mut app, window, bar(0), true);
            step(&mut app, window, world_point, true);
            // No ghost under a dragged item.
            assert_eq!(sprites(&mut app), 0);
            let w = app.world_mut();
            match cancel {
                0 => w
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(KeyCode::Escape),
                1 => w
                    .resource_mut::<ButtonInput<MouseButton>>()
                    .press(MouseButton::Right),
                _ => w.get_mut::<Window>(window).unwrap().focused = false,
            }
            // step clears the mouse's edges first, so run the cancel frame directly.
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .release(MouseButton::Right);
            app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
            // Losing focus stows a held machine, as it does without a drag.
            let held = (cancel < 2).then_some(Item::Mill);
            assert_eq!(game(&app).hotbar.held(), held);
            // The release that follows neither swaps nor equips.
            step(&mut app, window, bar(3), true);
            step(&mut app, window, bar(3), false);
            assert_eq!(game(&app).hotbar.held(), held);
            assert_eq!(equipped_and_items(&app).1, START);
            assert_eq!(game(&app).machines, [None, None]);
        }
    }

    #[test]
    fn a_drag_ends_when_its_stack_empties() {
        let (mut app, window) = app();
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .hotbar
            .add(Item::Wood, 2);
        step(&mut app, window, bar(2), true);
        step(&mut app, window, bar(4), true);
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .hotbar
            .take(Item::Wood);
        step(&mut app, window, bar(4), true);
        step(&mut app, window, bar(0), false);
        assert_eq!(equipped_and_items(&app), (None, START));
    }

    #[test]
    fn drag_preview_commit_cancel_and_reverse() {
        let (mut app, window) = app();
        for (key, at) in [(KeyCode::Digit1, FEEDER), (KeyCode::Digit2, MACHINE)] {
            tap(&mut app, window, at, key);
            step(&mut app, window, at, true);
            step(&mut app, window, at, false);
        }
        assert_eq!(
            app.world().resource::<Session>().0.endpoints(),
            Some([FEEDER, MACHINE])
        );
        step(&mut app, window, FEEDER, true);
        step(&mut app, window, Point(0., 0.), true);
        step(&mut app, window, Point(0., 2.), true);
        assert!(app.world().resource::<Session>().0.line.route.0.is_empty());
        step(&mut app, window, MACHINE, false);
        assert_eq!(
            app.world().resource::<Session>().0.line.route,
            simulation::test_line().route
        );
        step(&mut app, window, MACHINE, true);
        step(&mut app, window, Point(1., 2.), false);
        assert_eq!(
            app.world().resource::<Session>().0.line.route,
            simulation::test_line().route
        );
        step(&mut app, window, MACHINE, true);
        step(&mut app, window, Point(3., -1.), true);
        step(&mut app, window, Point(-3., -1.), true);
        step(&mut app, window, FEEDER, false);
        let w = app.world_mut();
        let route = &w.resource::<Session>().0.line.route;
        assert_eq!(route.len(), 9);
        assert_eq!(route.0[0], FEEDER);
        assert_eq!(w.query::<&BeltLog>().iter(w).count(), 9);
        // Equip the feeder from the bar, then relocate it. The old belt must disappear.
        step(&mut app, window, bar(0), true);
        step(&mut app, window, bar(0), false);
        step(&mut app, window, Point(-4., 0.), true);
        let w = app.world_mut();
        assert_eq!(w.resource::<Session>().0.machines[0], Some(Point(-4., 0.)));
        assert_eq!(w.query::<&BeltLog>().iter(w).count(), 0);
    }

    // Stand beside the first tree with the axe in hand.
    fn arm(app: &mut App, window: Entity) {
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.player = Point(-1., -2.);
        g.hotbar.add(Item::Axe, 1);
        tap(app, window, Point(0., 0.), KeyCode::Digit3);
    }

    // Click, then run the swing out, returning the trees hit so far.
    fn click(app: &mut App, window: Entity, p: Point) -> Vec<usize> {
        step(app, window, p, true);
        step(app, window, p, false);
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.update(simulation::SWING, Point::default());
        (0..g.trees.len())
            .filter(|&i| g.trees[i].hits > 0 || g.trees[i].cooldown > 0.)
            .collect()
    }

    #[test]
    fn a_click_with_the_axe_harvests_the_tree_under_the_cursor() {
        let (mut app, window) = app();
        arm(&mut app, window);
        // Beside the tree: a swing, but a miss.
        step(&mut app, window, Point(-2., -2.6), true);
        assert!(game(&app).swing.is_some());
        step(&mut app, window, Point(-2., -2.6), false);
        assert!(click(&mut app, window, Point(-2., -2.6)).is_empty());
        // The crown counts, and no machine has to be placed.
        assert_eq!(click(&mut app, window, Point(-2., -0.8)), [0]);
        assert_eq!(game(&app).trees[0].hits, 1);
        for _ in 1..simulation::CHOPS {
            click(&mut app, window, Point(-2., -0.8));
        }
        assert!(game(&app).trees[0].cooldown > 0.);
        let wood = game(&app).drops.iter().filter(|l| l.item == Item::Wood);
        assert_eq!(wood.count(), simulation::LOGS as usize);
    }

    #[test]
    fn the_highlighted_tree_is_the_one_hit() {
        let (mut app, window) = app();
        app.add_systems(Update, highlight.after(pointer));
        let highlight = app
            .world_mut()
            .spawn((Selector::Swing, Transform::default(), Visibility::Hidden))
            .id();
        arm(&mut app, window);
        let mut hits = 0;
        for x in -14..=2 {
            for y in -14..=2 {
                let p = Point(x as f32 * 0.25, y as f32 * 0.25);
                for tree in &mut app.world_mut().resource_mut::<Session>().0.trees {
                    (tree.cooldown, tree.hits) = (0., 0);
                }
                step(&mut app, window, p, false);
                let w = app.world();
                let shown =
                    (*w.get::<Visibility>(highlight).unwrap() == Visibility::Visible).then(|| {
                        w.get::<Transform>(highlight)
                            .unwrap()
                            .translation
                            .truncate()
                    });
                let hit = click(&mut app, window, p);
                let expected = hit
                    .first()
                    .map(|&i| pos(game(&app).trees[i].at) + Vec2::Y * 23.);
                assert_eq!(shown, expected, "{p:?}");
                hits += hit.len();
            }
        }
        assert!(hits > 0);
        // No highlight without the axe.
        tap(&mut app, window, Point(-2., -2.), KeyCode::Digit4);
        assert_eq!(
            app.world().get::<Visibility>(highlight),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn the_bar_and_a_placement_click_do_not_swing() {
        let (mut app, window) = app();
        app.add_systems(Update, highlight.after(pointer));
        let highlight = app
            .world_mut()
            .spawn((Selector::Swing, Transform::default(), Visibility::Hidden))
            .id();
        arm(&mut app, window);
        // A tree in reach, hidden behind the first slot.
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.trees[0].at = Point(-6., -5.);
        g.player = Point(-6., -4.);
        assert_eq!(g.tree_at(bar(0)), Some(0));
        step(&mut app, window, bar(0), false);
        assert_eq!(
            app.world().get::<Visibility>(highlight),
            Some(&Visibility::Hidden)
        );
        step(&mut app, window, bar(0), true);
        assert!(game(&app).swing.is_none());
        step(&mut app, window, bar(0), false);
        assert_eq!(game(&app).hotbar.held(), Some(Item::Feeder));
        step(&mut app, window, FEEDER, true);
        assert_eq!(game(&app).machines[0], Some(FEEDER));
        assert!(game(&app).swing.is_none());
    }

    #[test]
    fn a_press_on_a_connectable_machine_starts_a_belt_instead_of_swinging() {
        let (mut app, window) = app();
        arm(&mut app, window);
        app.world_mut().resource_mut::<Session>().0.machines = [Some(FEEDER), Some(MACHINE)];
        step(&mut app, window, FEEDER, true);
        assert!(game(&app).swing.is_none());
        assert!(sprites(&mut app) > 0);
    }

    #[test]
    fn a_tree_in_front_of_a_machine_takes_the_axe_but_not_a_belt_press() {
        let (mut app, window) = app();
        arm(&mut app, window);
        // Tree 0 stands at (-2, -2), so its crown covers the lower half of this machine.
        let behind = Point(-2., -1.);
        let crown = Point(-2., -0.9);
        app.world_mut().resource_mut::<Session>().0.machines = [Some(behind), Some(MACHINE)];
        assert!(machine_at(pos(crown), [behind, MACHINE]).is_some());
        // Above the crown the machine is visible and takes the press.
        assert_eq!(swing_aim(game(&app), pos(Point(-2., -0.4))), None);
        assert_eq!(click(&mut app, window, crown), [0]);
        app.world_mut().resource_mut::<Session>().0.trees[0].cooldown = 0.;
        app.world_mut().resource_mut::<Session>().0.hotbar.unequip();
        step(&mut app, window, crown, true);
        assert!(sprites(&mut app) > 0);
    }

    #[test]
    fn machines_are_drawn_by_row() {
        let (mut app, window) = app();
        let at = Point(3., 2.);
        tap(&mut app, window, at, KeyCode::Digit1);
        step(&mut app, window, at, true);
        let world = app.world_mut();
        let machine = world
            .query_filtered::<(&Transform, &Sprite), With<Installed>>()
            .iter(world)
            .find(|(_, s)| s.custom_size == Some(Vec2::splat(MACHINE_SIZE)))
            .unwrap()
            .0
            .translation
            .z;
        // The worker stands at 50.5 - y and a tree at 50 - y.
        let worker = |y: f32| 50.5 - y;
        assert!(worker(at.1 - 0.8) > machine + 0.05);
        assert!(worker(at.1 + 0.8) < machine);
        assert!(50. - (at.1 - 1.) > machine + 0.05);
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
        assert!(panel_position(FEEDER, STOCK_WIDTH, &route).y < 0.);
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
        // The axe lies on this row.
        assert!(!game.connect(drag.route()));
        game.drops.clear();
        assert!(game.connect(drag.route()));
        game.update(5., Point::default());
        assert!(game.trees[0].cooldown > 0.);
    }
}
