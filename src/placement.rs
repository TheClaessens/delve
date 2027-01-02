use super::*;
use crate::catalog::MachineKind;
use crate::factory::Machine;

#[derive(Component)]
pub struct Installed;

#[derive(Resource, Default)]
pub struct Drag {
    // Machine, cell and validity of the placement ghost.
    ghost: Option<(MachineKind, Point, bool)>,
    // The machines a belt from the start of the path can go to.
    goals: Vec<Point>,
    // Whether the drag started at a machine that takes belts, against their direction.
    backward: bool,
    path: Vec<Point>,
    preview: Vec<Entity>,
    // Whether the preview shows that the path would be refused.
    blocked: bool,
}

// The machine drawn at this point, if a belt can start there.
fn machine_at(game: &Game, world: Vec2) -> Option<&Machine> {
    let f = &game.factory;
    let at = Point(world.x / TILE, world.y / TILE);
    let mut machines = f.machines.iter();
    machines.find(|m| m.drawn_over(at) && !f.partners(m.id).is_empty())
}

// Fill skipped cells during fast drags, and erase the tail when retracing.
fn extend(path: &mut Vec<Point>, goal: Point, ends: &[Point]) {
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
        if ends.contains(&at) {
            break;
        }
    }
}

impl Drag {
    // Whether Escape has something to cancel here: a belt drag or a held machine.
    pub fn can_cancel(&self, held: Option<Item>) -> bool {
        self.laying_belt() || held.and_then(Item::machine).is_some()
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

    // The machine that the path has reached.
    fn reached(&self) -> Option<Point> {
        let last = self.path.last()?;
        self.goals.iter().copied().find(|goal| goal == last)
    }

    fn route(&self) -> Route {
        let mut points = self.path.clone();
        // A temporary endpoint gives the last preview tile its heading.
        if points.len() > 1 && self.reached().is_none() {
            let b = points[points.len() - 1];
            let a = points[points.len() - 2];
            points.push(Point(2. * b.0 - a.0, 2. * b.1 - a.1));
        }
        if self.backward {
            points.reverse();
        }
        Route(points)
    }

    // The machine that the path has reached, or all that it can still reach.
    fn targets(&self) -> Vec<Point> {
        self.reached().map_or(self.goals.clone(), |goal| vec![goal])
    }

    // Whether none of them would accept this path. Enemies and loot can change that at any time.
    fn is_blocked(&self, game: &Game) -> bool {
        self.targets().iter().all(|&goal| {
            let ends = [self.path[0], goal];
            self.path.iter().any(|&p| !game.allows_belt(p, ends))
        })
    }

    fn preview(&mut self, commands: &mut Commands, game: &Game, factory: &Handle<Image>) {
        self.clear(commands);
        let route = self.route();
        let reached = self.reached();
        let goals = self.targets();
        self.blocked = self.is_blocked(game);
        let color = if self.blocked {
            Color::srgba(1., 0.28, 0.22, 0.9)
        } else if reached.is_some() {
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
        for goal in goals {
            self.frame(commands, goal, color);
        }
    }

    // Lines around a machine.
    fn frame(&mut self, commands: &mut Commands, machine: Point, color: Color) {
        let center = pos(machine) + MACHINE_LIFT;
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
pub fn panel_position(at: Point, width: f32, occupied: &[Point]) -> Vec2 {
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
// unless what is held takes it apart or points at something it fits in front of it.
pub fn swing_aim(game: &Game, world: Vec2) -> Option<Point> {
    let aim = Point(world.x / TILE, world.y / TILE);
    let machine = machine_at(game, world)
        .filter(|m| !game.takes_apart(m.kind))
        .map(|m| m.at.1);
    machine
        .is_none_or(|row| game.aims_before(aim, row))
        .then_some(aim)
}

pub fn pointer(
    mut commands: Commands,
    mut drag: ResMut<Drag>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    item_drag: Res<hud::ItemDrag>,
    crafting: Res<crafting::Crafting>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera2d>>,
    assets: Res<AssetServer>,
) {
    let left = MouseButton::Left;
    let Ok(window) = windows.single() else { return };
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    let machine = session.0.hotbar.held().and_then(Item::machine);
    // An item on the cursor hides the ghost, and its cancel leaves the machine held.
    if item_drag.blocks_world() {
        drag.clear(&mut commands);
        drag.path.clear();
        return;
    }
    // The press that closes the crafting panel does nothing else, so a held machine stays.
    if crafting.cancelled {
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
    // The world is hidden behind the bar, the worn slots and the crafting panel.
    let covered = item_drag.over_bar || crafting.covers;
    let pressed = mouse.just_pressed(left) && !covered;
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
    if let Some(kind) = machine {
        let Some(p) = world.filter(|_| !covered) else {
            drag.clear(&mut commands);
            return;
        };
        let grid = (p / TILE).round();
        let at = Point(grid.x, grid.y);
        if pressed && session.0.place(kind, at) {
            drag.clear(&mut commands);
            session.0.hotbar.unequip();
        } else {
            let valid = session.0.can_place(at);
            if drag.ghost == Some((kind, at, valid)) {
                return;
            }
            drag.clear(&mut commands);
            drag.ghost = Some((kind, at, valid));
            let mut ghost = machines::body(kind, &assets);
            ghost.color = if valid {
                Color::srgba(0.65, 1., 0.75, 0.8)
            } else {
                Color::srgba(1., 0.25, 0.2, 0.8)
            };
            let t = Transform::from_translation((pos(at) + MACHINE_LIFT).extend(110.));
            drag.preview.push(commands.spawn((ghost, t)).id());
        }
        return;
    }
    if pressed && let Some(aim) = world.and_then(|p| swing_aim(&session.0, p)) {
        // Only the one that fits what is held does something.
        session.0.swing_at(aim);
        session.0.eat();
        session.0.wear();
        return;
    }
    if !mouse.pressed(left) && !mouse.just_released(left) {
        drag.clear(&mut commands);
        drag.path.clear();
        return;
    }
    let hit = world.and_then(|p| machine_at(&session.0, p));
    if pressed {
        let Some(start) = hit else { return };
        drag.path = vec![start.at];
        drag.goals = session.0.factory.partners(start.id);
        drag.backward = start.kind.takes_belts();
        drag.preview(&mut commands, &session.0, &factory);
    }
    if drag.path.is_empty() {
        return;
    }
    if let Some(p) = world {
        let grid = (p / TILE)
            .round()
            .clamp(Vec2::splat(-EDGE as f32), Vec2::splat(EDGE as f32));
        let start = drag.path[0];
        let hit = hit
            .map(|m| m.at)
            .filter(|at| *at == start || drag.goals.contains(at));
        let goal = hit.unwrap_or(Point(grid.x, grid.y));
        if drag.path.last() != Some(&goal) {
            if drag.reached().is_some() {
                drag.path.pop();
            }
            let mut ends = drag.goals.clone();
            ends.push(start);
            extend(&mut drag.path, goal, &ends);
            drag.preview(&mut commands, &session.0, &factory);
        }
    }
    if drag.blocked != drag.is_blocked(&session.0) {
        drag.preview(&mut commands, &session.0, &factory);
    }
    if !mouse.just_released(left) {
        return;
    }
    drag.clear(&mut commands);
    // Released over the machine that the path has reached, and not over what covers it.
    let over = hit.map(|m| m.at).filter(|_| !covered);
    let complete = over.is_some() && over == drag.reached();
    let route = drag.route();
    drag.path.clear();
    let known = session.0.factory.belts.iter().any(|b| b.route == route);
    if complete && !known {
        session.0.connect(route);
    }
}

// What is drawn of the factory: each machine and where it stands, and the route of each belt.
#[derive(Resource, Default)]
pub struct Drawn {
    machines: Vec<(u32, Point)>,
    belts: Vec<Route>,
}

// Draws the machines and belts again once they are no longer what is drawn, whatever changed
// them.
pub fn redraw(
    mut commands: Commands,
    session: Res<Session>,
    mut drawn: ResMut<Drawn>,
    installed: Query<Entity, With<Installed>>,
    assets: Res<AssetServer>,
) {
    let factory = &session.0.factory;
    let machines = || factory.machines.iter().map(|m| (m.id, m.at));
    let belts = || factory.belts.iter().map(|b| &b.route);
    if drawn.machines.iter().copied().eq(machines()) && drawn.belts.iter().eq(belts()) {
        return;
    }
    drawn.machines = machines().collect();
    drawn.belts = belts().cloned().collect();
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
    let factory = assets.load("factory.png");
    for machine in &game.factory.machines {
        let (id, kind, at) = (machine.id, machine.kind, machine.at);
        commands
            .spawn((
                Installed,
                machines::body(kind, assets),
                // Ordered by row with trees and the worker, and behind both on its own row.
                Transform::from_translation((pos(at) + MACHINE_LIFT).extend(49.9 - at.1)),
                sources::Jolts::new(machine),
            ))
            .with_children(|c| machines::front(c, kind, id, assets));
        commands.spawn((Installed, machines::Panel::new(id)));
    }
    for (belt, Belt { route, .. }) in game.factory.belts.iter().enumerate() {
        for i in 0..route.len() {
            let (sprite, t) = belt_tile(route, &factory, i);
            if let Some(strip) = arrow_strip(belt, &sprite, t) {
                commands.spawn((Installed, strip));
            }
            commands.spawn((Installed, sprite, t));
            commands.spawn((
                Installed,
                BeltCargo {
                    belt,
                    index: i,
                    shown: None,
                },
                Sprite::default(),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use catalog::SourceKind;
    use simulation::{FEEDER, MACHINE, test_route};

    // An 800x600 window with the camera on the map origin.
    fn app() -> (App, Entity) {
        let (mut app, window) = hud::tests::app();
        app.init_resource::<Drag>()
            .init_resource::<crafting::Crafting>()
            .init_resource::<Drawn>()
            .add_systems(
                Update,
                (
                    hud::equip,
                    pointer,
                    redraw,
                    (move_cargo, dress_cargo),
                    animate_belt,
                )
                    .chain(),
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

    // The sprites of a preview: none that belong to the factory as it is drawn.
    type Preview = (Without<Installed>, Without<ChildOf>);

    fn sprites(app: &mut App) -> usize {
        let world = app.world_mut();
        let mut sprites = world.query_filtered::<&Sprite, Preview>();
        sprites.iter(world).count()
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
        assert_eq!(game(&app).spots()[0], Some(FEEDER));
        step(&mut app, window, FEEDER, false);
        step(&mut app, window, Point(0., 0.), true);
        assert_eq!(game(&app).spots()[0], Some(FEEDER));
    }

    #[test]
    fn the_ghost_follows_the_held_machine() {
        let (mut app, window) = app();
        let ghost = |app: &mut App| {
            let world = app.world_mut();
            let mut sprites = world.query_filtered::<&Sprite, Preview>();
            let sprites: Vec<_> = sprites.iter(world).collect();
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
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .install(under, MACHINE);
        let press = Point(bar(0).0 + 0.25, bar(0).1 + 0.375);
        assert!(machine_at(game(&app), pos(press)).is_some());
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
        // Only the ghost.
        assert_eq!(sprites(&mut app), 1);
        assert_eq!(game(&app).spots()[1], Some(MACHINE));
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
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .install(FEEDER, MACHINE);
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
            assert_eq!(game(&app).spots(), [None, None]);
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
        assert_eq!(game(&app).spots(), [Some(FEEDER), Some(MACHINE)]);
        step(&mut app, window, FEEDER, true);
        step(&mut app, window, Point(0., 0.), true);
        step(&mut app, window, Point(0., 2.), true);
        assert!(game(&app).factory.belts.is_empty());
        step(&mut app, window, MACHINE, false);
        assert_eq!(game(&app).belt().route, test_route());
        step(&mut app, window, MACHINE, true);
        step(&mut app, window, Point(1., 2.), false);
        assert_eq!(game(&app).belt().route, test_route());
        step(&mut app, window, MACHINE, true);
        step(&mut app, window, Point(3., -1.), true);
        step(&mut app, window, Point(-3., -1.), true);
        step(&mut app, window, FEEDER, false);
        let w = app.world_mut();
        let route = &w.resource::<Session>().0.belt().route;
        assert_eq!(route.len(), 9);
        assert_eq!(route.0[0], FEEDER);
        assert_eq!(w.query::<&BeltCargo>().iter(w).count(), 9);
        // The pickaxe takes the feeder away, and the drawing of its belt goes with it.
        let g = &mut w.resource_mut::<Session>().0;
        g.player = Point(FEEDER.0, FEEDER.1 - 1.);
        g.hotbar.add(Item::Pickaxe, 1);
        // The mill has left its slot, so the pickaxe is the second.
        tap(&mut app, window, FEEDER, KeyCode::Digit2);
        for _ in 0..simulation::MACHINE_HITS {
            click(&mut app, window, FEEDER);
        }
        step(&mut app, window, FEEDER, false);
        assert_eq!(game(&app).spots(), [None, Some(MACHINE)]);
        let w = app.world_mut();
        assert_eq!(w.query::<&BeltCargo>().iter(w).count(), 0);
    }

    #[test]
    fn with_the_pickaxe_a_press_on_a_machine_swings_and_starts_no_belt() {
        let (mut app, window) = app();
        app.add_systems(Update, highlight.after(pointer));
        let highlight = app
            .world_mut()
            .spawn((Selector::Swing, Transform::default(), Visibility::Hidden))
            .id();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.install(FEEDER, MACHINE);
        g.player = Point(FEEDER.0, FEEDER.1 - 1.);
        g.hotbar.add(Item::Pickaxe, 1);
        tap(&mut app, window, Point(0., 0.), KeyCode::Digit3);
        // The marker is on the feeder only while the cursor is, and it can be reached.
        let shown = |app: &App| {
            let seen = app.world().get::<Visibility>(highlight) == Some(&Visibility::Visible);
            let place = app.world().get::<Transform>(highlight).unwrap();
            seen.then(|| place.translation.truncate())
        };
        step(&mut app, window, FEEDER, false);
        assert_eq!(shown(&app), Some(pos(FEEDER) + MACHINE_LIFT));
        step(&mut app, window, MACHINE, false);
        assert_eq!(shown(&app), None);
        step(&mut app, window, FEEDER, true);
        assert!(
            game(&app)
                .swing
                .as_ref()
                .is_some_and(simulation::Swing::hits)
        );
        assert_eq!(sprites(&mut app), 0);
        step(&mut app, window, FEEDER, false);
        // One that is out of reach is swung at and missed, and still starts no belt.
        app.world_mut().resource_mut::<Session>().0.swing = None;
        step(&mut app, window, MACHINE, true);
        assert!(game(&app).swing.as_ref().is_some_and(|s| !s.hits()));
        assert_eq!(sprites(&mut app), 0);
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
        (0..g.sources.len())
            .filter(|&i| g.sources[i].hits > 0 || g.sources[i].cooldown > 0.)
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
        assert_eq!(game(&app).sources[0].hits, 1);
        for _ in 1..SourceKind::Tree.spec().hits {
            click(&mut app, window, Point(-2., -0.8));
        }
        assert!(game(&app).sources[0].cooldown > 0.);
        let wood = game(&app).drops.iter().filter(|l| l.item == Item::Wood);
        assert_eq!(wood.count(), SourceKind::Tree.spec().drops[0].1 as usize);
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
            // Further down, the bar takes the click.
            for y in -12..=2 {
                let p = Point(x as f32 * 0.25, y as f32 * 0.25);
                for tree in &mut app.world_mut().resource_mut::<Session>().0.sources {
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
                    .map(|&i| pos(game(&app).sources[i].at) + Vec2::Y * 23.);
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
        g.sources[0].at = Point(-6., -5.);
        g.player = Point(-6., -4.);
        assert!(g.aims_before(bar(0), 0.));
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
        assert_eq!(game(&app).spots()[0], Some(FEEDER));
        assert!(game(&app).swing.is_none());
    }

    // The world position under the middle of a worn slot.
    fn worn(app: &mut App, place: catalog::Place) -> Point {
        let world = app.world_mut();
        let mut slots = world.query::<(&hud::WornSlot, hud::Area)>();
        let slot = slots.iter(world).find(|s| s.0.0 == place).unwrap();
        let at = hud::rect(slot.1).center() - Vec2::new(400., 300.);
        Point(at.x / TILE, -at.y / TILE)
    }

    #[test]
    fn a_click_in_the_world_wears_the_held_piece_and_one_on_its_slot_takes_it_off() {
        use catalog::Place::{Body, Head};
        let (mut app, window) = app();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.hotbar.slots = default();
        for item in [Item::HideCap, Item::Axe, Item::HideVest] {
            g.hotbar.add(item, 1);
        }
        let (head, body) = (worn(&mut app, Head), worn(&mut app, Body));
        // A click on the empty slot wears nothing.
        tap(&mut app, window, FEEDER, KeyCode::Digit1);
        click(&mut app, window, head);
        assert_eq!(game(&app).worn.head, None);
        click(&mut app, window, FEEDER);
        assert_eq!(game(&app).worn.head, Some(Item::HideCap));
        assert_eq!(game(&app).hotbar.count(Item::HideCap), 0);
        tap(&mut app, window, FEEDER, KeyCode::Digit3);
        click(&mut app, window, FEEDER);
        assert_eq!(game(&app).worn.body, Some(Item::HideVest));

        // With an axe in hand every click in the world is a swing, and none of these is.
        tap(&mut app, window, FEEDER, KeyCode::Digit2);
        let gap = Point(head.0, (head.1 + body.1) / 2.);
        for (at, left) in [
            (gap, [Some(Item::HideCap), Some(Item::HideVest)]),
            (body, [Some(Item::HideCap), None]),
            (body, [Some(Item::HideCap), None]),
            (head, [None, None]),
        ] {
            step(&mut app, window, at, true);
            assert!(game(&app).swing.is_none());
            step(&mut app, window, at, false);
            let worn = game(&app).worn;
            assert_eq!([worn.head, worn.body], left);
        }
        assert_eq!(game(&app).hotbar.held(), Some(Item::Axe));
        for item in [Item::HideCap, Item::HideVest] {
            assert_eq!(game(&app).hotbar.count(item), 1);
        }
        step(&mut app, window, FEEDER, true);
        assert!(game(&app).swing.is_some());
    }

    #[test]
    fn an_item_dropped_on_a_worn_slot_stays_in_its_place() {
        use catalog::Place::{Body, Head};
        let (mut app, window) = app();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.hotbar.slots = default();
        for item in [Item::BoneHelm, Item::Axe] {
            g.hotbar.add(item, 1);
        }
        g.worn.head = Some(Item::HideCap);
        let (bar_before, worn_before) = (g.hotbar.clone(), g.worn);
        for place in [Head, Body] {
            let to = worn(&mut app, place);
            for slot in [0, 1] {
                step(&mut app, window, bar(slot), true);
                step(&mut app, window, to, true);
                assert!(app.world().resource::<hud::ItemDrag>().source().is_some());
                step(&mut app, window, to, false);
                step(&mut app, window, to, false);
                let g = game(&app);
                assert_eq!((&g.hotbar, g.worn), (&bar_before, worn_before));
                assert!(g.swing.is_none());
            }
        }
    }

    #[test]
    fn a_press_on_a_connectable_machine_starts_a_belt_instead_of_swinging() {
        let (mut app, window) = app();
        arm(&mut app, window);
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .install(FEEDER, MACHINE);
        step(&mut app, window, FEEDER, true);
        assert!(game(&app).swing.is_none());
        assert!(sprites(&mut app) > 0);
    }

    #[test]
    fn a_press_on_an_enemy_in_front_of_a_machine_swings_and_starts_no_belt() {
        let (mut app, window) = app();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.install(FEEDER, MACHINE);
        g.player = Point(FEEDER.0 - 1.5, FEEDER.1);
        g.enemies
            .add(catalog::EnemyKind::Boar, Point(FEEDER.0 - 0.8, FEEDER.1));
        g.hotbar.slots[2] = Some(catalog::Stack {
            item: Item::BronzeSword,
            count: 1,
        });
        g.hotbar.equip(2);
        let between = Point(FEEDER.0 - 0.5, FEEDER.1);
        assert!(machine_at(game(&app), pos(between)).is_some());
        step(&mut app, window, between, true);
        assert!(game(&app).swing.is_some());
        assert_eq!(sprites(&mut app), 0);
        step(&mut app, window, between, false);
        // Something that is not swung still starts a belt there.
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.swing = None;
        g.hotbar.add(Item::Wood, 1);
        g.hotbar.equip(3);
        assert_eq!(g.hotbar.held(), Some(Item::Wood));
        step(&mut app, window, between, true);
        assert!(game(&app).swing.is_none() && sprites(&mut app) > 0);
    }

    #[test]
    fn a_belt_preview_shows_an_enemy_that_walks_onto_it_and_off() {
        let (mut app, window) = app();
        let g = &mut app.world_mut().resource_mut::<Session>().0;
        g.install(FEEDER, MACHINE);
        g.sources.clear();
        g.drops.clear();
        g.player = Point(0., -4.);
        let to = Point(FEEDER.0 + 3., FEEDER.1);
        step(&mut app, window, FEEDER, true);
        step(&mut app, window, to, true);
        let color = |app: &mut App| {
            let world = app.world_mut();
            let mut all = world.query_filtered::<&Sprite, Preview>();
            let colors: Vec<Color> = all.iter(world).map(|s| s.color).collect();
            assert!(colors.len() > 4 && colors.iter().all(|c| *c == colors[0]));
            colors[0]
        };
        let free = color(&mut app);
        let enemies = &mut app.world_mut().resource_mut::<Session>().0.enemies;
        enemies.add(catalog::EnemyKind::Boar, Point(to.0 - 1., to.1));
        step(&mut app, window, to, true);
        assert_ne!(color(&mut app), free);
        let enemies = &mut app.world_mut().resource_mut::<Session>().0.enemies;
        enemies.list.clear();
        step(&mut app, window, to, true);
        assert_eq!(color(&mut app), free);
    }

    #[test]
    fn a_tree_in_front_of_a_machine_takes_the_axe_but_not_a_belt_press() {
        let (mut app, window) = app();
        arm(&mut app, window);
        // Tree 0 stands at (-2, -2), so its crown covers the lower half of this machine.
        let behind = Point(-2., -1.);
        let crown = Point(-2., -0.9);
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .install(behind, MACHINE);
        assert!(machine_at(game(&app), pos(crown)).is_some());
        // Above the crown the machine is visible and takes the press.
        assert_eq!(swing_aim(game(&app), pos(Point(-2., -0.4))), None);
        assert_eq!(click(&mut app, window, crown), [0]);
        app.world_mut().resource_mut::<Session>().0.sources[0].cooldown = 0.;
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
            goals: vec![FEEDER],
            backward: true,
            path: vec![MACHINE],
            ..default()
        };
        extend(&mut drag.path, FEEDER, &[FEEDER, MACHINE]);
        let route = drag.route();
        assert_eq!(route.len(), 7);
        assert!(route.is_junction(1));
        assert!(panel_position(FEEDER, 102., &route.0).y < 0.);
    }

    #[test]
    fn retracing_removes_a_detour_and_live_trees_block_placement() {
        let mut drag = Drag {
            goals: vec![MACHINE],
            path: vec![FEEDER],
            ..default()
        };
        for p in [Point(-3., -2.), Point(3., -2.), MACHINE] {
            extend(&mut drag.path, p, &[FEEDER, MACHINE]);
        }
        let mut game = simulation::test_game();
        game.player = Point(0., -4.);
        assert!(!game.connect(drag.route()));
        extend(&mut drag.path, Point(-3., -2.), &[FEEDER, MACHINE]);
        assert_eq!(drag.path.len(), 3);
        game.sources[0].cooldown = 1.;
        extend(&mut drag.path, Point(3., -2.), &[FEEDER, MACHINE]);
        extend(&mut drag.path, MACHINE, &[FEEDER, MACHINE]);
        // The axe lies on this row.
        assert!(!game.connect(drag.route()));
        game.drops.clear();
        assert!(game.connect(drag.route()));
        game.update(5., Point::default());
        assert!(game.sources[0].cooldown > 0.);
    }
}
