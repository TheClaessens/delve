use super::*;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::sprite::Anchor;
use hotbar::{SLOTS, Stack};

const SLOT: f32 = 60.;
const SPACING: f32 = 68.;
const MARGIN: f32 = 12.;
// An equipped slot grows past its click rectangle by this much on every side.
const GROW: f32 = 3.;
pub const BAR_HEIGHT: f32 = MARGIN + SLOT + GROW;
const BAR_WIDTH: f32 = (SLOTS - 1) as f32 * SPACING + SLOT;
// Narrower windows would push the outer slots off screen.
pub const MIN_WINDOW_WIDTH: f32 = BAR_WIDTH + 2. * MARGIN;
// Trackpad pixels per slot.
const SCROLL_STEP: f32 = 40.;
// Screen pixels a press may wobble and still count as a click.
const DRAG_START: f32 = 8.;
const FACE: u32 = 0x523e48;

// A left press on a slot, which becomes a drag once it moves.
struct Press {
    slot: usize,
    at: Vec2,
    item: Option<Item>,
    // Stays set once the cursor has strayed, also by leaving the window.
    moved: bool,
}

#[derive(Resource, Default)]
pub struct ItemDrag {
    press: Option<Press>,
    // Set for the frame in which Escape or right click ends a drag.
    cancelled: bool,
}

impl ItemDrag {
    // The slot whose item is on the cursor.
    pub fn source(&self) -> Option<usize> {
        self.press
            .as_ref()
            .filter(|p| p.moved && p.item.is_some())
            .map(|p| p.slot)
    }

    // While true, the world ignores the cursor and the cancel buttons.
    pub fn blocks_world(&self) -> bool {
        self.cancelled || self.source().is_some()
    }
}

// Logical screen pixels with a top-left origin, like the cursor position.
pub fn slot_rect(window: Vec2, index: usize) -> Rect {
    let left = ((window.x - BAR_WIDTH) / 2.).round() + index as f32 * SPACING;
    let top = window.y - MARGIN - SLOT;
    Rect::new(left, top, left + SLOT, top + SLOT)
}

pub fn slot_at(window: Vec2, cursor: Vec2) -> Option<usize> {
    (0..SLOTS).find(|&i| slot_rect(window, i).contains(cursor))
}

// Includes the gaps, so a near miss never acts on the world behind the bar.
pub fn over_bar(window: Vec2, cursor: Vec2) -> bool {
    slot_rect(window, 0)
        .union(slot_rect(window, SLOTS - 1))
        .inflate(GROW)
        .contains(cursor)
}

#[derive(Component)]
pub struct Slot {
    pub index: usize,
    shown: Option<Stack>,
    icon: Option<Entity>,
    count: Entity,
    face: Entity,
}

fn label(text: String, size: f32, x: f32, y: f32) -> impl Bundle {
    (
        Text2d::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        Transform::from_xyz(x, y, 5.),
    )
}

pub fn spawn(mut commands: Commands) {
    for index in 0..SLOTS {
        let count = commands
            .spawn((label(String::new(), 18., 26., -27.), Anchor::BOTTOM_RIGHT))
            .id();
        let face = commands
            .spawn((block(54., 54., FACE), Transform::from_xyz(0., 0., 1.)))
            .id();
        commands
            .spawn((
                Slot {
                    index,
                    shown: None,
                    icon: None,
                    count,
                    face,
                },
                block(SLOT, SLOT, 0x302432),
                Transform::default(),
            ))
            .with_children(|c| {
                c.spawn(label((index + 1).to_string(), 14., -20., 18.));
            })
            .add_children(&[face, count]);
    }
}

pub fn icon(c: &mut ChildSpawnerCommands, item: Item, assets: &AssetServer) {
    let (sheet, x, y, size) = match item {
        Item::Feeder => ("factory.png", 3, 8, 44.),
        Item::Mill => ("factory.png", 3, 7, 44.),
        Item::Axe => ("town.png", 7, 10, 44.),
        Item::Wood => ("town.png", 10, 8, 40.),
        Item::Planks => return planks(c, 0.),
    };
    c.spawn((
        tile(&assets.load(sheet), x, y, 1, size),
        Transform::from_xyz(0., 0., 2.),
    ));
}

pub fn show(
    mut commands: Commands,
    session: Res<Session>,
    assets: Res<AssetServer>,
    mut slots: Query<(Entity, &mut Slot, &mut Sprite)>,
    mut labels: Query<&mut Text2d>,
) {
    let hotbar = &session.0.hotbar;
    for (entity, mut slot, mut sprite) in &mut slots {
        let equipped = hotbar.equipped == Some(slot.index);
        let size = Vec2::splat(if equipped { SLOT + 2. * GROW } else { SLOT });
        if sprite.custom_size != Some(size) {
            sprite.custom_size = Some(size);
            sprite.color = block(0., 0., if equipped { 0xfff6b6 } else { 0x302432 }).color;
        }
        let stack = hotbar.slots[slot.index];
        if slot.shown == stack {
            continue;
        }
        let item = stack.map(|s| s.item);
        if slot.shown.map(|s| s.item) != item {
            if let Some(old) = slot.icon.take() {
                commands.entity(old).despawn();
            }
            slot.icon = item.map(|item| {
                commands
                    .spawn((
                        Transform::from_xyz(0., 1., 1.),
                        Visibility::default(),
                        ChildOf(entity),
                    ))
                    .with_children(|c| icon(c, item, &assets))
                    .id()
            });
        }
        if let Ok(mut label) = labels.get_mut(slot.count) {
            label.0 = match stack {
                Some(Stack {
                    item: Item::Wood | Item::Planks,
                    count,
                }) => count.to_string(),
                _ => String::new(),
            };
        }
        slot.shown = stack;
    }
}

// Puts the dragged icon on the cursor, dims its slot and lights the one under it.
pub fn show_drag(
    drag: Res<ItemDrag>,
    windows: Query<&Window>,
    slots: Query<&Slot>,
    mut faces: Query<&mut Sprite>,
    mut icons: Query<&mut Transform>,
) {
    let dragged = drag.source().and_then(|source| {
        let window = windows.single().ok()?;
        Some((source, window.size(), window.cursor_position()?))
    });
    for slot in &slots {
        let mut face = FACE;
        let mut icon_at = Vec3::new(0., 1., 1.);
        if let Some((source, window, cursor)) = dragged {
            if source == slot.index {
                face = 0x2a1f2a;
                let d = cursor - slot_rect(window, source).center();
                // Far enough forward to pass over every slot and count.
                icon_at = Vec3::new(d.x, -d.y, 20.);
            } else if slot_at(window, cursor) == Some(slot.index) {
                face = 0x8f7078;
            }
        }
        if let Ok(mut sprite) = faces.get_mut(slot.face) {
            sprite.color = block(0., 0., face).color;
        }
        if let Some(mut t) = slot.icon.and_then(|id| icons.get_mut(id).ok()) {
            t.translation = icon_at;
        }
    }
}

pub fn equip(
    mut drag: ResMut<ItemDrag>,
    mut scroll: Local<f32>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    windows: Query<&Window>,
) {
    use KeyCode::*;
    let Ok(window) = windows.single() else { return };
    drag.cancelled = false;
    if !window.focused {
        drag.press = None;
        *scroll = 0.;
        return;
    }
    // Dropping the press also makes the coming release do nothing.
    if keys.just_pressed(Escape) || mouse.just_pressed(MouseButton::Right) {
        drag.cancelled = drag.source().is_some();
        drag.press = None;
    }
    let rows = [
        [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7],
        [
            Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7,
        ],
    ];
    for row in rows {
        if let Some(i) = row.iter().position(|&k| keys.just_pressed(k)) {
            session.0.hotbar.equip(i);
        }
    }
    let cursor = window.cursor_position();
    let hit = cursor.and_then(|p| slot_at(window.size(), p));
    let item_in = |session: &Session, i: usize| session.0.hotbar.slots[i].map(|s| s.item);
    if mouse.just_pressed(MouseButton::Left) {
        drag.press = hit.zip(cursor).map(|(slot, at)| Press {
            slot,
            at,
            item: item_in(&session, slot),
            moved: false,
        });
    }
    if let Some(press) = &mut drag.press {
        press.moved |= cursor.is_none_or(|p| press.at.distance(p) > DRAG_START);
    }
    // The stack can empty under the cursor, for instance by loading the feeder.
    if drag
        .press
        .as_ref()
        .is_some_and(|p| p.moved && item_in(&session, p.slot) != p.item)
    {
        drag.press = None;
    }
    // Equip on release, so a press never shows a placement ghost.
    if mouse.just_released(MouseButton::Left)
        && let Some(press) = drag.press.take()
    {
        if press.moved && press.item.is_some() {
            if let Some(to) = hit {
                session.0.hotbar.swap(press.slot, to);
            }
        } else if hit == Some(press.slot) || !press.moved {
            session.0.hotbar.equip(press.slot);
        }
    }
    // Scrolling must not interrupt a belt drag.
    let y = wheel.delta.y;
    if y == 0. || mouse.pressed(MouseButton::Left) {
        return;
    }
    let y = slots_scrolled(wheel.unit, y, cfg!(target_os = "macos"));
    if y * *scroll < 0. {
        *scroll = 0.;
    }
    *scroll += y;
    if scroll.abs() >= 1. {
        session.0.hotbar.step(*scroll < 0.);
        *scroll %= 1.;
    }
}

// macOS reports trackpads in pixels and scales wheel notches by speed, so there any line delta
// is a full notch. Elsewhere touchpads and fine wheels send fractions of a line.
fn slots_scrolled(unit: MouseScrollUnit, y: f32, macos: bool) -> f32 {
    match unit {
        MouseScrollUnit::Pixel => y / SCROLL_STEP,
        MouseScrollUnit::Line if macos => y.signum(),
        MouseScrollUnit::Line => y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_geometry_is_centered_and_the_bar_covers_the_gaps() {
        let window = Vec2::new(800., 600.);
        assert_eq!(slot_rect(window, 0), Rect::new(166., 528., 226., 588.));
        assert_eq!(slot_rect(window, 6).max.x, 800. - 166.);
        assert_eq!(slot_at(window, Vec2::new(196., 558.)), Some(0));
        assert_eq!(slot_at(window, Vec2::new(604., 558.)), Some(6));
        let gap = Vec2::new(230., 558.);
        assert_eq!(slot_at(window, gap), None);
        assert!(over_bar(window, gap));
        assert!(!over_bar(window, Vec2::new(150., 558.)));
        assert!(!over_bar(window, Vec2::new(400., 520.)));
    }

    #[test]
    fn keys_clicks_and_scrolling_equip_slots() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<ItemDrag>()
            .insert_resource(Session(Game::new(), None))
            .add_systems(Update, equip);
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                resolution: (800, 600).into(),
                ..default()
            })
            .id();
        // Run one frame, then forget its edges and scrolling.
        let frame = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            world.resource_mut::<ButtonInput<MouseButton>>().clear();
            world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
            *world.resource_mut::<AccumulatedMouseScroll>() = default();
            world.resource::<Session>().0.hotbar.equipped
        };
        let key = |app: &mut App, key: KeyCode| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            frame(app)
        };
        let mouse = |app: &mut App, slot: usize, pressed: bool| {
            let world = app.world_mut();
            let at = slot_rect(Vec2::new(800., 600.), slot).center();
            world
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(at));
            let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
            if pressed {
                mouse.press(MouseButton::Left);
            } else {
                mouse.release(MouseButton::Left);
            }
            frame(app)
        };
        let scroll = |app: &mut App, unit: MouseScrollUnit, y: f32| {
            let mut wheel = app.world_mut().resource_mut::<AccumulatedMouseScroll>();
            wheel.unit = unit;
            wheel.delta = Vec2::new(0., y);
            frame(app)
        };
        use MouseScrollUnit::{Line, Pixel};

        assert_eq!(key(&mut app, KeyCode::Digit7), Some(6));
        assert_eq!(key(&mut app, KeyCode::Numpad2), Some(1));

        assert_eq!(mouse(&mut app, 3, true), Some(1));
        assert_eq!(mouse(&mut app, 3, false), Some(3));
        mouse(&mut app, 4, true);
        assert_eq!(mouse(&mut app, 5, false), Some(3));

        assert_eq!(scroll(&mut app, Line, -3.), Some(4));
        assert_eq!(scroll(&mut app, Line, 1.), Some(3));
        key(&mut app, KeyCode::Digit7);
        assert_eq!(scroll(&mut app, Line, -1.), Some(0));
        assert_eq!(scroll(&mut app, Line, 1.), Some(6));

        key(&mut app, KeyCode::Digit1);
        assert_eq!(scroll(&mut app, Pixel, -25.), Some(0));
        assert_eq!(scroll(&mut app, Pixel, -25.), Some(1));
        // Reversing drops the 10 pixels left over.
        assert_eq!(scroll(&mut app, Pixel, 35.), Some(1));
        assert_eq!(scroll(&mut app, Pixel, 5.), Some(0));

        mouse(&mut app, 2, true);
        assert_eq!(scroll(&mut app, Line, -1.), Some(0));
        assert_eq!(mouse(&mut app, 2, false), Some(2));

        // Leaving the window aborts a press, even on an empty slot.
        mouse(&mut app, 4, true);
        let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
        w.set_cursor_position(None);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        assert_eq!(frame(&mut app), Some(2));
        // So does Escape, before the press becomes a drag.
        mouse(&mut app, 0, true);
        assert_eq!(key(&mut app, KeyCode::Escape), Some(2));
        assert_eq!(mouse(&mut app, 0, false), Some(2));

        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        assert_eq!(key(&mut app, KeyCode::Digit5), Some(2));
        assert_eq!(scroll(&mut app, Line, -1.), Some(2));
        assert_eq!(mouse(&mut app, 4, true), Some(2));
        assert_eq!(mouse(&mut app, 4, false), Some(2));
    }

    #[test]
    fn fractional_lines_add_up_except_on_macos() {
        use MouseScrollUnit::{Line, Pixel};
        assert_eq!(slots_scrolled(Line, 0.1, false), 0.1);
        assert_eq!(slots_scrolled(Line, -0.1, true), -1.);
        assert_eq!(slots_scrolled(Line, 3., true), 1.);
        for macos in [true, false] {
            assert_eq!(slots_scrolled(Pixel, SCROLL_STEP, macos), 1.);
        }
    }

    #[test]
    fn the_whole_bar_fits_the_smallest_window() {
        let window = Vec2::new(MIN_WINDOW_WIDTH, 360.);
        assert!(slot_rect(window, 0).min.x >= GROW);
        assert!(slot_rect(window, SLOTS - 1).max.x <= window.x - GROW);
    }

    #[test]
    fn display_follows_the_hotbar() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<ItemDrag>()
            .insert_resource(Session(Game::new(), None))
            .add_systems(Startup, spawn)
            .add_systems(Update, (show, show_drag).chain());
        app.update();
        // The icon entity, count text and highlight of one slot.
        let slot = |app: &mut App, index: usize| {
            let world = app.world_mut();
            let (slot, sprite) = world
                .query::<(&Slot, &Sprite)>()
                .iter(world)
                .find(|(slot, _)| slot.index == index)
                .unwrap();
            let (icon, count, size) = (slot.icon, slot.count, sprite.custom_size.unwrap().x);
            (
                icon,
                world.get::<Text2d>(count).unwrap().0.clone(),
                size > SLOT,
            )
        };
        let (feeder, count, equipped) = slot(&mut app, 0);
        assert!(feeder.is_some() && count.is_empty() && !equipped);
        assert_eq!(slot(&mut app, 2), (None, String::new(), false));

        let hotbar = |app: &mut App, change: fn(&mut hotbar::Hotbar)| {
            change(&mut app.world_mut().resource_mut::<Session>().0.hotbar);
            app.update();
        };
        hotbar(&mut app, |h| {
            h.add(Item::Wood, 3);
            h.equip(2);
        });
        let (wood, count, equipped) = slot(&mut app, 2);
        assert!(wood.is_some() && equipped);
        assert_eq!(count, "3");
        assert_eq!(slot(&mut app, 0).0, feeder);

        hotbar(&mut app, |h| {
            h.add(Item::Wood, 2);
            h.equip(0);
        });
        assert_eq!(slot(&mut app, 2), (wood, "5".into(), false));
        assert!(slot(&mut app, 0).2);

        hotbar(&mut app, |h| {
            h.take(Item::Wood);
        });
        assert_eq!(slot(&mut app, 2), (None, String::new(), false));
        assert!(app.world().get_entity(wood.unwrap()).is_err());

        // A dragged icon follows the cursor from its slot, which dims, over a lit target.
        let window = Vec2::new(800., 600.);
        let mut cursor = Window {
            resolution: window.as_uvec2().into(),
            ..default()
        };
        cursor.set_cursor_position(Some(slot_rect(window, 4).center()));
        app.world_mut().spawn(cursor);
        app.world_mut().resource_mut::<ItemDrag>().press = Some(Press {
            slot: 0,
            at: slot_rect(window, 0).center(),
            item: Some(Item::Feeder),
            moved: true,
        });
        app.update();
        let icon_at = |app: &App| {
            app.world()
                .get::<Transform>(feeder.unwrap())
                .unwrap()
                .translation
        };
        assert_eq!(icon_at(&app), Vec3::new(4. * SPACING, 0., 20.));
        let mut faces = [0, 4].map(|index| {
            let world = app.world_mut();
            let face = world
                .query::<&Slot>()
                .iter(world)
                .find(|s| s.index == index)
                .unwrap()
                .face;
            world.get::<Sprite>(face).unwrap().color
        });
        assert!(faces.iter().all(|&c| c != block(0., 0., FACE).color));
        faces.reverse();
        assert_ne!(faces[0], faces[1]);
        app.world_mut().resource_mut::<ItemDrag>().press = None;
        app.update();
        assert_eq!(icon_at(&app), Vec3::new(0., 1., 1.));

        hotbar(&mut app, |h| h.add(Item::Planks, 1));
        let (planks, count, _) = slot(&mut app, 2);
        assert_eq!(count, "1");
        let parts = app.world().get::<Children>(planks.unwrap()).unwrap();
        assert_eq!(parts.len(), 6);
    }
}
