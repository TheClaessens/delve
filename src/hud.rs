use super::*;
use bevy::input::keyboard::Key;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use catalog::Place;
use hotbar::{ROW, SLOTS};
use simulation::{MAX_HURT, SAFE, STARVING, WAKING};

const SLOT: f32 = 60.;
const GAP: f32 = 8.;
pub const MARGIN: f32 = 12.;
// An equipped slot grows past its click rectangle by this much on every side.
const GROW: f32 = 3.;
const ROWS: f32 = (SLOTS / ROW) as f32;
pub const BAR_WIDTH: f32 = ROW as f32 * (SLOT + GAP) - GAP + 2. * GROW;
const BAR_HEIGHT: f32 = MARGIN + ROWS * (SLOT + GAP) - GAP + GROW;
// The hunger meter above the bar: a row of mushrooms, each worth one eaten mushroom.
const PIPS: usize = 10;
// The larger of the two mushrooms in the tile, at twice its size.
const PIP: Rect = Rect {
    min: Vec2::new(80., 34.),
    max: Vec2::new(90., 45.),
};
const PIP_SCALE: f32 = 2.;
const METER_LIFT: f32 = 4.;
const METER_PADDING: f32 = 4.;
// With this many left, they jump to warn.
const FEW: f32 = 2.;
// The hearts beside it, above the right end of the bar.
const HEARTS: usize = 5;
const HEART_HEALTH: f32 = MAX_HURT / HEARTS as f32;
// The whole heart in its tile. The half one is a tile further.
const HEART: Rect = Rect {
    min: Vec2::new(451., 3.),
    max: Vec2::new(461., 13.),
};
const HEART_GAP: f32 = 4.;
const HEARTS_WIDTH: f32 =
    HEARTS as f32 * (10. * PIP_SCALE + HEART_GAP) - HEART_GAP + 2. * (METER_PADDING + GROW);
// Seconds that they jump after a hit.
const JOLT: f32 = 0.35;
// Where the meter above the bar starts, and how high it is.
pub const METER_BOTTOM: f32 = BAR_HEIGHT + METER_LIFT;
pub const METER_HEIGHT: f32 = 11. * PIP_SCALE + 2. * (METER_PADDING + GROW);
// The strip along the bottom that the bar and the meter cover.
pub const HEIGHT: f32 = METER_BOTTOM + METER_HEIGHT;
// The slots for what is worn, to the right of the bar and as high. This includes the gap between
// the two, so that no click falls through it.
const GEAR_WIDTH: f32 = GAP + SLOT + 2. * GROW;
// The darkened picture in an empty one.
const GHOST: Color = Color::srgba(0.35, 0.3, 0.35, 0.6);
// Narrower windows would push the worn slots off screen, as the bar stays in the middle, and in
// lower ones the bar would cover the player.
pub const MIN_WINDOW: Vec2 = Vec2::new(BAR_WIDTH + 2. * (GEAR_WIDTH + MARGIN - GROW), 480.);
// Trackpad pixels per slot.
const SCROLL_STEP: f32 = 40.;
// Screen pixels a press may wobble and still count as a click.
const DRAG_START: f32 = 8.;
const FRAME: u32 = 0x302432;
const FACE: u32 = 0x523e48;
// Where an icon rests, relative to the middle of its slot.
const LIFT: Vec2 = Vec2::new(0., -1.);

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
    // The slot under the cursor.
    hit: Option<usize>,
    // The worn slot under the cursor.
    worn: Option<Place>,
    // The bar or the worn slots. Includes the gaps, so a near miss never acts on the world
    // behind them.
    pub over_bar: bool,
}

impl ItemDrag {
    // The slot whose item is on the cursor.
    pub fn source(&self) -> Option<usize> {
        self.press
            .as_ref()
            .filter(|p| p.moved && p.item.is_some())
            .map(|p| p.slot)
    }

    // The slot under the cursor.
    pub fn hovered(&self) -> Option<usize> {
        self.hit
    }

    pub fn hovered_worn(&self) -> Option<Place> {
        self.worn
    }

    // While true, the world ignores the cursor and the cancel buttons.
    pub fn blocks_world(&self) -> bool {
        self.cancelled || self.source().is_some()
    }
}

#[derive(Component, Default, Clone)]
pub struct Bar;
#[derive(Component)]
pub struct Hunger;
#[derive(Component)]
pub struct Pip(usize);
#[derive(Component)]
pub struct Hearts;
#[derive(Component)]
pub struct Heart(usize);
// Covers the view after a fall, until the player has woken up.
#[derive(Component)]
pub struct Curtain;
#[derive(Component, Default, Clone)]
pub struct Slot(pub usize);
// Holds the worn slots. They are no places of the hotbar, so they are no `Slot`.
#[derive(Component)]
pub struct Gear;
#[derive(Component)]
pub struct WornSlot(pub Place);
// The picture in a worn slot, and the item it shows.
#[derive(Component)]
pub struct WornIcon(Place, Option<Item>);
// How much less a hit takes, in numbers. Only there while something is worn.
#[derive(Component)]
pub struct Protection;
#[derive(Component, Default, Clone)]
pub struct Icon(Option<Item>);
#[derive(Component, Default, Clone)]
pub struct Amount;

type NumberOnly = (With<Protection>, Without<WornIcon>);
// What hides the world behind it.
type Shielding = Or<(With<Bar>, With<Gear>)>;

pub type Area = (&'static ComputedNode, &'static UiGlobalTransform);

// Logical screen pixels with a top-left origin, like the cursor position.
pub fn rect((node, at): (&ComputedNode, &UiGlobalTransform)) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(at.translation * scale, node.size() * scale)
}

fn slot(index: usize) -> impl Scene {
    // The key that equips it.
    let key = if index < ROW {
        (index + 1).to_string()
    } else {
        String::new()
    };
    bsn! {
        Slot(index)
        Node {
            width: px(SLOT),
            height: px(SLOT),
            border: px(GROW),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
        }
        Outline { width: px(GROW), color: Color::NONE }
        Children [
            Icon
            Node { flex_direction: FlexDirection::Column }
            --
            Text(key)
            TextFont { font_size: px(14.) }
            Node { position_type: PositionType::Absolute, left: px(3.), top: px(1.) }
            --
            Amount
            Text
            TextFont { font_size: px(18.) }
            Node { position_type: PositionType::Absolute, right: px(1.), bottom: px(-1.) }
        ]
    }
}

pub fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    commands
        .spawn((
            Hunger,
            Node {
                justify_self: JustifySelf::Center,
                align_self: AlignSelf::End,
                margin: UiRect::bottom(px(METER_BOTTOM)),
                padding: px(METER_PADDING).all(),
                border: px(GROW).all(),
                column_gap: px(2.),
                ..default()
            },
            BackgroundColor(rgb(FACE)),
            BorderColor::all(rgb(FRAME)),
        ))
        .with_children(|c| {
            for i in 0..PIPS {
                c.spawn((
                    Pip(i),
                    ImageNode {
                        image: assets.load("town.png"),
                        rect: Some(PIP),
                        ..default()
                    },
                    Node {
                        width: px(PIP.width() * PIP_SCALE),
                        height: px(PIP.height() * PIP_SCALE),
                        ..default()
                    },
                ));
            }
        });
    commands
        .spawn((
            Hearts,
            Node {
                justify_self: JustifySelf::Center,
                align_self: AlignSelf::End,
                // From the middle to the end of the bar.
                left: px((BAR_WIDTH - HEARTS_WIDTH) / 2.),
                margin: UiRect::bottom(px(METER_BOTTOM)),
                padding: px(METER_PADDING).all(),
                border: px(GROW).all(),
                width: px(HEARTS_WIDTH),
                height: px(METER_HEIGHT),
                column_gap: px(HEART_GAP),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(rgb(FACE)),
            BorderColor::all(rgb(FRAME)),
        ))
        .with_children(|c| {
            for i in 0..HEARTS {
                c.spawn((
                    Heart(i),
                    ImageNode {
                        image: assets.load("delve.png"),
                        rect: Some(HEART),
                        ..default()
                    },
                    Node {
                        width: px(HEART.width() * PIP_SCALE),
                        height: px(HEART.height() * PIP_SCALE),
                        ..default()
                    },
                ));
            }
        });
    spawn_gear(&mut commands, &assets);
    commands.spawn((
        Curtain,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::NONE),
        // Over the bar and under the pause menu.
        ZIndex(1),
        Pickable::IGNORE,
    ));
    commands.spawn_scene(bsn! {
        Bar
        Node {
            justify_self: JustifySelf::Center,
            align_self: AlignSelf::End,
            margin: UiRect::bottom(px(MARGIN - GROW)),
            padding: px(GROW),
            width: px(BAR_WIDTH),
            column_gap: px(GAP),
            row_gap: px(GAP),
            // The first row stays at the bottom.
            flex_wrap: FlexWrap::WrapReverse,
        }
        Children [ {(0..SLOTS).map(slot).collect::<Vec<_>>()} ]
    });
}

// The head above the body, and the number over them in the strip of the meters.
fn spawn_gear(commands: &mut Commands, assets: &AssetServer) {
    let frame = || (BackgroundColor(rgb(FACE)), BorderColor::all(rgb(FRAME)));
    let gear = Node {
        justify_self: JustifySelf::Center,
        align_self: AlignSelf::End,
        // From the middle to beside the bar.
        left: px((BAR_WIDTH + GEAR_WIDTH) / 2.),
        margin: UiRect::bottom(px(MARGIN - GROW)),
        padding: UiRect {
            left: px(GAP + GROW),
            ..px(GROW).all()
        },
        width: px(GEAR_WIDTH),
        flex_direction: FlexDirection::Column,
        row_gap: px(GAP),
        ..default()
    };
    commands.spawn((Gear, gear)).with_children(|c| {
        for place in Place::ALL {
            let slot = Node {
                width: px(SLOT),
                height: px(SLOT),
                border: px(GROW).all(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            };
            c.spawn((WornSlot(place), slot, frame()))
                .with_children(|c| {
                    let (picture, node) = worn_picture(place, None, assets);
                    let lift = UiTransform::from_translation(Val2::px(LIFT.x, LIFT.y));
                    c.spawn((WornIcon(place, None), picture, node, lift));
                });
        }
        let node = Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            right: px(0.),
            bottom: px(METER_BOTTOM - MARGIN + GROW),
            width: px(SLOT + 2. * GROW),
            height: px(METER_HEIGHT),
            border: px(GROW).all(),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        let font = TextFont {
            font_size: px(18.).into(),
            ..default()
        };
        c.spawn((Protection, node, frame()))
            .with_child((Text::default(), font));
    });
}

// What is worn in a place, or the ghost of the kind of piece that goes there.
fn worn_picture(place: Place, item: Option<Item>, assets: &AssetServer) -> (ImageNode, Node) {
    let usual = match place {
        Place::Head => Item::HideCap,
        Place::Body => Item::HideVest,
    };
    let (mut picture, size) = picture(item.unwrap_or(usual), assets);
    if item.is_none() {
        picture.color = GHOST;
    }
    let node = Node {
        width: px(size),
        height: px(size),
        ..default()
    };
    (picture, node)
}

pub fn gear(
    session: Res<Session>,
    assets: Res<AssetServer>,
    mut icons: Query<(&mut WornIcon, &mut ImageNode, &mut Node)>,
    mut boxes: Query<(&mut Node, &Children), NumberOnly>,
    mut texts: Query<&mut Text>,
) {
    let worn = session.0.worn;
    for (mut icon, mut picture, mut node) in &mut icons {
        let item = worn.at(icon.0);
        if icon.1 != item {
            icon.1 = item;
            (*picture, *node) = worn_picture(icon.0, item, &assets);
        }
    }
    let protection = worn.protection();
    for (mut node, children) in &mut boxes {
        let display = if protection > 0. {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        if let Ok(mut text) = texts.get_mut(children[0]) {
            text.set_if_neq(Text(protection.to_string()));
        }
    }
}

// Mushrooms light up from the left, and the last one fades as hunger grows. Few of them jump,
// and with none left the whole row and its frame pulse red.
pub fn hunger(
    session: Res<Session>,
    time: Res<Time>,
    mut frames: Query<&mut BorderColor, With<Hunger>>,
    mut pips: Query<(&Pip, &mut ImageNode, &mut UiTransform)>,
) {
    let left = (1. - session.0.hunger / STARVING) * PIPS as f32;
    let t = time.elapsed_secs();
    let (empty, border) = if left > 0. {
        (Color::srgb(0.25, 0.2, 0.25), rgb(FRAME))
    } else {
        let alarm = Color::srgb(0.7 + 0.25 * (t * 5.).sin(), 0.15, 0.15);
        (alarm, alarm)
    };
    for mut frame in &mut frames {
        frame.set_if_neq(BorderColor::all(border));
    }
    for (pip, mut image, mut at) in &mut pips {
        let lit = (left - pip.0 as f32).clamp(0., 1.);
        image.color = if lit < 1. {
            empty.mix(&Color::WHITE, lit)
        } else {
            Color::WHITE
        };
        let jump = if lit > 0. && left <= FEW {
            -4. * (t * 7. + pip.0 as f32).sin().max(0.)
        } else {
            0.
        };
        at.set_if_neq(UiTransform::from_translation(Val2::px(0., jump)));
    }
}

// Hearts go out from the right by halves. All of them jump after a hit, and the last one keeps
// doing so. A player who is alive has at least half a heart.
pub fn hearts(
    session: Res<Session>,
    time: Res<Time>,
    mut frames: Query<&mut BorderColor, With<Hearts>>,
    mut hearts: Query<(&Heart, &mut ImageNode, &mut UiTransform)>,
) {
    let g = &session.0;
    let health = (MAX_HURT - g.hurt).floor().max(1.);
    // After a fall there is no hit to show.
    let struck = g.hurt > 0. && g.safe > SAFE - JOLT;
    let t = time.elapsed_secs();
    for mut frame in &mut frames {
        let color = if struck { 0xe43b44 } else { FRAME };
        frame.set_if_neq(BorderColor::all(rgb(color)));
    }
    for (heart, mut image, mut at) in &mut hearts {
        let halves = health - heart.0 as f32 * HEART_HEALTH;
        let half = halves > 0. && halves < HEART_HEALTH;
        let art = if half {
            Rect {
                min: HEART.min + Vec2::X * 16.,
                max: HEART.max + Vec2::X * 16.,
            }
        } else {
            HEART
        };
        let color = if halves > 0. {
            Color::WHITE
        } else {
            Color::srgb(0.25, 0.2, 0.25)
        };
        if image.rect != Some(art) || image.color != color {
            (image.rect, image.color) = (Some(art), color);
        }
        let jump = if struck {
            -6. * ((SAFE - g.safe) * 18. + heart.0 as f32).sin().abs()
        } else if halves > 0. && health <= HEART_HEALTH {
            -4. * (t * 7.).sin().max(0.)
        } else {
            0.
        };
        at.set_if_neq(UiTransform::from_translation(Val2::px(0., jump)));
    }
}

// Dark at the moment of a fall, when the player is already back at the start.
pub fn curtain(session: Res<Session>, mut curtains: Query<&mut BackgroundColor, With<Curtain>>) {
    let waking = ((session.0.safe - SAFE) / (WAKING - SAFE)).clamp(0., 1.);
    // Black for a moment before it lifts.
    let dark = (waking * 1.4).min(1.);
    for mut color in &mut curtains {
        color.set_if_neq(BackgroundColor(rgb(0x181425).with_alpha(dark)));
    }
}

// The picture of an item: its sheet, its column and row there, and its size.
fn tile_of(item: Item) -> (&'static str, u32, u32, f32) {
    match item {
        Item::Feeder => ("factory.png", 3, 8, 44.),
        Item::Mill => ("factory.png", 3, 7, 44.),
        Item::Stove => ("factory.png", 4, 6, 44.),
        Item::Furnace => ("delve.png", 6, 0, 44.),
        Item::Bench => ("delve.png", 7, 0, 44.),
        Item::Anvil => ("delve.png", 8, 0, 44.),
        Item::Axe => ("town.png", 7, 10, 44.),
        Item::Pickaxe => ("town.png", 7, 9, 44.),
        Item::BronzeSword => ("delve.png", 9, 0, 44.),
        Item::Wood => ("town.png", 10, 8, 40.),
        Item::Planks => ("delve.png", 5, 0, 40.),
        Item::Stone => ("delve.png", 2, 0, 40.),
        Item::BronzeOre => ("delve.png", 3, 0, 40.),
        Item::BronzeBar => ("delve.png", 4, 0, 40.),
        Item::Mushroom => ("town.png", 5, 2, 40.),
        Item::Stew => ("stew.png", 0, 0, 40.),
        Item::Bone => ("delve.png", 18, 0, 40.),
        Item::RawMeat => ("delve.png", 19, 0, 40.),
        Item::Hide => ("delve.png", 20, 0, 40.),
        Item::Gel => ("delve.png", 21, 0, 40.),
        Item::Roast => ("delve.png", 22, 0, 40.),
        Item::BoneClub => ("delve.png", 23, 0, 44.),
        Item::RustySword => ("delve.png", 24, 0, 44.),
        Item::HideCap => ("delve.png", 25, 0, 44.),
        Item::HideVest => ("delve.png", 26, 0, 44.),
        Item::BoneHelm => ("delve.png", 27, 0, 44.),
    }
}

pub fn icon_tile(item: Item, assets: &AssetServer) -> Sprite {
    let (sheet, x, y, size) = tile_of(item);
    tile(&assets.load(sheet), x, y, 1, size)
}

// An item on the ground.
pub fn icon(c: &mut ChildSpawnerCommands, item: Item, assets: &AssetServer) {
    let mut sprite = icon_tile(item, assets);
    // Smaller than one that stands, so it reads as something to pick up.
    if item.machine().is_some() {
        sprite.custom_size = Some(Vec2::splat(32.));
    }
    c.spawn((sprite, Transform::from_xyz(0., 0., 2.)));
}

// The same picture for the interface, and its size there.
pub fn picture(item: Item, assets: &AssetServer) -> (ImageNode, f32) {
    let Sprite { image, rect, .. } = icon_tile(item, assets);
    let picture = ImageNode {
        image,
        rect,
        ..default()
    };
    (picture, tile_of(item).3)
}

fn slot_icon(c: &mut ChildSpawnerCommands, item: Item, assets: &AssetServer) {
    let (picture, size) = picture(item, assets);
    c.spawn((
        picture,
        Node {
            width: px(size),
            height: px(size),
            ..default()
        },
    ));
}

pub fn show(
    mut commands: Commands,
    session: Res<Session>,
    drag: Res<ItemDrag>,
    assets: Res<AssetServer>,
    windows: Query<&Window>,
    mut slots: Query<(
        &Slot,
        Area,
        &mut BackgroundColor,
        &mut BorderColor,
        &mut Outline,
    )>,
    mut icons: Query<(
        Entity,
        &ChildOf,
        &mut Icon,
        &mut UiTransform,
        Has<GlobalZIndex>,
    )>,
    mut amounts: Query<(&ChildOf, &mut Text), With<Amount>>,
) {
    let hotbar = &session.0.hotbar;
    let cursor = windows.single().ok().and_then(Window::cursor_position);
    let dragged = drag.source().zip(cursor);
    for (slot, _, mut face, mut frame, mut outline) in &mut slots {
        let color = match dragged {
            Some((source, _)) if source == slot.0 => 0x2a1f2a,
            Some(_) if drag.hit == Some(slot.0) => 0x8f7078,
            _ => FACE,
        };
        face.set_if_neq(BackgroundColor(rgb(color)));
        let equipped = hotbar.equipped == Some(slot.0);
        let color = rgb(if equipped { 0xfff6b6 } else { FRAME });
        frame.set_if_neq(BorderColor::all(color));
        outline.color = if equipped { color } else { Color::NONE };
    }
    for (entity, parent, mut icon, mut t, raised) in &mut icons {
        let Ok((slot, area, ..)) = slots.get(parent.0) else {
            continue;
        };
        let item = hotbar.slots[slot.0].map(|s| s.item);
        if icon.0 != item {
            icon.0 = item;
            let mut entity = commands.entity(entity);
            entity.despawn_children();
            if let Some(item) = item {
                entity.with_children(|c| slot_icon(c, item, &assets));
            }
        }
        // A dragged icon is on the cursor and passes over every slot and count.
        let held_at = dragged.filter(|d| d.0 == slot.0).map(|d| d.1);
        let at = held_at.map_or(LIFT, |cursor| cursor - rect(area).center());
        t.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
        if held_at.is_some() && !raised {
            commands.entity(entity).insert(GlobalZIndex(1));
        } else if held_at.is_none() && raised {
            commands.entity(entity).remove::<GlobalZIndex>();
        }
    }
    for (parent, mut text) in &mut amounts {
        let Ok((slot, ..)) = slots.get(parent.0) else {
            continue;
        };
        text.set_if_neq(Text(match hotbar.slots[slot.0] {
            // One machine needs no number, and neither does one tool or piece of gear.
            Some(stack) if stack.item.is_resource() || stack.count > 1 => stack.count.to_string(),
            _ => String::new(),
        }));
    }
}

pub fn equip(
    mut drag: ResMut<ItemDrag>,
    mut scroll: Local<f32>,
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    characters: Res<ButtonInput<Key>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    windows: Query<&Window>,
    bars: Query<Area, Shielding>,
    slots: Query<(&Slot, Area)>,
    worn: Query<(&WornSlot, Area)>,
) {
    use KeyCode::*;
    let Ok(window) = windows.single() else { return };
    let cursor = window.cursor_position();
    let under = |area| cursor.is_some_and(|p| rect(area).contains(p));
    let hit = slots.iter().find(|s| under(s.1)).map(|s| s.0.0);
    drag.hit = hit;
    drag.worn = worn.iter().find(|s| under(s.1)).map(|s| s.0.0);
    drag.over_bar = bars.iter().any(under);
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
        [
            Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ],
        [
            Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
        ],
    ];
    for row in rows {
        if let Some(i) = row.iter().position(|&k| keys.just_pressed(k))
            && !zoom::typed(&characters)
        {
            session.0.equip(i);
        }
    }
    let item_in = |session: &Session, i: usize| session.0.hotbar.slots[i].map(|s| s.item);
    if mouse.just_pressed(MouseButton::Left) {
        drag.press = hit.zip(cursor).map(|(slot, at)| Press {
            slot,
            at,
            item: item_in(&session, slot),
            moved: false,
        });
        // At the press, as nothing can be dragged from here.
        if let Some(place) = drag.worn {
            session.0.take_off(place);
        }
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
            session.0.equip(press.slot);
        }
    }
    // Scrolling must not interrupt a belt drag.
    let y = wheel.delta.y;
    if y == 0. || mouse.pressed(MouseButton::Left) {
        return;
    }
    if zoom::modifier(&keys) {
        *scroll = 0.;
        return;
    }
    let y = slots_scrolled(wheel.unit, y, cfg!(target_os = "macos"));
    if y * *scroll < 0. {
        *scroll = 0.;
    }
    *scroll += y;
    if scroll.abs() >= 1. {
        session.0.scroll(*scroll < 0.);
        *scroll %= 1.;
    }
}

// macOS reports trackpads in pixels and scales wheel notches by speed, so there any line delta
// is a full notch. Elsewhere touchpads and fine wheels send fractions of a line.
pub fn slots_scrolled(unit: MouseScrollUnit, y: f32, macos: bool) -> f32 {
    match unit {
        MouseScrollUnit::Pixel => y / SCROLL_STEP,
        MouseScrollUnit::Line if macos => y.signum(),
        MouseScrollUnit::Line => y,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use bevy::camera::CameraUpdateSystems;
    use bevy::input::touch::Touches;
    use bevy::input_focus::InputFocusPlugin;
    use bevy::picking::{InteractionPlugin, PickingPlugin};
    use bevy::render::{camera::camera_system, texture::ManualTextureViews};
    use bevy::scene::ScenePlugin;
    use bevy::text::TextPlugin;
    use bevy::ui::UiPlugin;

    // The bar laid out in a window of 800 by 600, without its systems in Update.
    pub fn app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            WindowPlugin {
                primary_window: Some(Window {
                    focused: true,
                    resolution: (800, 600).into(),
                    ..default()
                }),
                ..default()
            },
            ImagePlugin::default(),
            TextPlugin,
            UiPlugin,
            ScenePlugin,
            // The engine's interface does not run without these.
            (InputFocusPlugin, PickingPlugin, InteractionPlugin),
        ))
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<Touches>()
        .init_resource::<ManualTextureViews>()
        .add_systems(PostUpdate, camera_system.in_set(CameraUpdateSystems))
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<Key>>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<ItemDrag>()
        .insert_resource(Session(simulation::kitted_game(), None))
        .add_systems(Startup, spawn);
        app.world_mut().spawn(Camera2d);
        app.update();
        let mut windows = app.world_mut().query_filtered::<Entity, With<Window>>();
        let window = windows.single(app.world()).unwrap();
        (app, window)
    }

    fn rects(app: &mut App) -> (Rect, Vec<Rect>) {
        let world = app.world_mut();
        let bar = world.query_filtered::<Area, With<Bar>>().single(world);
        let bar = rect(bar.unwrap());
        let mut slots = world.query::<(&Slot, Area)>();
        let mut slots: Vec<_> = slots.iter(world).map(|(s, a)| (s.0, rect(a))).collect();
        slots.sort_by_key(|s| s.0);
        (bar, slots.into_iter().map(|s| s.1).collect())
    }

    #[test]
    fn the_bar_is_centered_and_covers_the_gaps() {
        let (mut app, window) = app();
        let (bar, slots) = rects(&mut app);
        assert_eq!(bar, Rect::new(95., 457., 705., 591.));
        assert_eq!(slots[0], Rect::new(98., 528., 158., 588.));
        assert_eq!(slots[8], Rect::new(642., 528., 702., 588.));
        // The second row is above the first.
        assert_eq!(slots[9], Rect::new(98., 460., 158., 520.));
        app.add_systems(Update, equip);
        for (x, y, hit, over_bar) in [
            (128., 558., Some(0), true),
            (672., 558., Some(8), true),
            (162., 558., None, true),
            (80., 558., None, false),
            (672., 490., Some(17), true),
            (400., 524., None, true),
            (400., 450., None, false),
            // The worn slots, what is between them, and what is between them and the bar.
            (746., 490., None, true),
            (746., 524., None, true),
            (710., 490., None, true),
            (746., 450., None, false),
            (785., 490., None, false),
        ] {
            let mut window = app.world_mut().get_mut::<Window>(window).unwrap();
            window.set_cursor_position(Some(Vec2::new(x, y)));
            app.update();
            let drag = app.world().resource::<ItemDrag>();
            assert_eq!((drag.hit, drag.over_bar), (hit, over_bar), "{x},{y}");
        }
    }

    #[test]
    fn keys_clicks_and_scrolling_equip_slots() {
        let (mut app, window) = app();
        app.add_systems(Update, equip);
        let (_, slots) = rects(&mut app);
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
            let at = slots[slot].center();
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

        assert_eq!(key(&mut app, KeyCode::Digit9), Some(8));
        assert_eq!(key(&mut app, KeyCode::Numpad2), Some(1));

        assert_eq!(mouse(&mut app, 3, true), Some(1));
        assert_eq!(mouse(&mut app, 3, false), Some(3));
        mouse(&mut app, 4, true);
        assert_eq!(mouse(&mut app, 5, false), Some(3));

        assert_eq!(scroll(&mut app, Line, -3.), Some(4));
        assert_eq!(scroll(&mut app, Line, 1.), Some(3));
        key(&mut app, KeyCode::Digit9);
        assert_eq!(scroll(&mut app, Line, -1.), Some(0));
        assert_eq!(scroll(&mut app, Line, 1.), Some(8));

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
    fn the_meter_empties_from_the_right_above_the_bar() {
        let (mut app, _) = app();
        app.add_systems(Update, hunger);
        // How many mushrooms are fully lit, and how many are dark.
        let mut count = |hunger: f32| {
            app.world_mut().resource_mut::<Session>().0.hunger = hunger;
            app.update();
            let world = app.world_mut();
            let mut pips = world.query::<(&Pip, &ImageNode)>();
            let mut pips: Vec<_> = pips.iter(world).map(|(p, i)| (p.0, i.color)).collect();
            pips.sort_by_key(|p| p.0);
            let lit = pips.iter().take_while(|p| p.1 == Color::WHITE).count();
            let dark = pips.iter().rev().take_while(|p| p.1 == pips[9].1).count();
            (lit, dark)
        };
        assert_eq!(count(0.), (10, 10));
        assert_eq!(count(50.), (5, 5));
        // The sixth is fading.
        assert_eq!(count(45.), (5, 4));
        assert_eq!(count(STARVING), (0, 10));
        let (bar, _) = rects(&mut app);
        let world = app.world_mut();
        let meter = world.query_filtered::<Area, With<Hunger>>().single(world);
        let meter = rect(meter.unwrap());
        assert_eq!(meter.max.y, bar.min.y - METER_LIFT);
        assert_eq!(meter.min.y, 600. - HEIGHT);
        assert_eq!(meter.center().x, bar.center().x);
    }

    #[test]
    fn hearts_go_out_by_halves_beside_the_hunger_meter() {
        let (mut app, _) = app();
        app.add_systems(Update, hearts);
        // How many hearts are whole, half and dark.
        let mut count = |hurt: f32| {
            app.world_mut().resource_mut::<Session>().0.hurt = hurt;
            app.update();
            let world = app.world_mut();
            let mut query = world.query::<(&Heart, &ImageNode)>();
            let all: Vec<_> = query.iter(world).map(|(_, i)| i.clone()).collect();
            let count = |lit: bool, whole: bool| {
                let all = all.iter();
                all.filter(|i| (i.color == Color::WHITE) == lit && (i.rect == Some(HEART)) == whole)
                    .count()
            };
            assert_eq!(count(false, false), 0);
            (count(true, true), count(true, false), count(false, true))
        };
        assert_eq!(count(0.), (5, 0, 0));
        assert_eq!(count(1.), (4, 1, 0));
        // Health that is still on its way back does not show.
        assert_eq!(count(1.9), (4, 0, 1));
        assert_eq!(count(7.), (1, 1, 3));
        assert_eq!(count(9.9), (0, 1, 4));
        let (bar, _) = rects(&mut app);
        let world = app.world_mut();
        let hearts = world.query_filtered::<Area, With<Hearts>>().single(world);
        let hearts = rect(hearts.unwrap());
        let hunger = world.query_filtered::<Area, With<Hunger>>().single(world);
        let hunger = rect(hunger.unwrap());
        assert_eq!((hearts.min.y, hearts.max.y), (hunger.min.y, hunger.max.y));
        assert_eq!(hearts.max.x, bar.max.x);
        assert!(hearts.min.x > hunger.max.x + GAP);
    }

    #[test]
    fn the_view_is_dark_only_after_a_fall() {
        let (mut app, _) = app();
        app.add_systems(Update, curtain);
        for (safe, dark) in [(0., 0.), (SAFE, 0.), (WAKING, 1.)] {
            app.world_mut().resource_mut::<Session>().0.safe = safe;
            app.update();
            let world = app.world_mut();
            let mut query = world.query_filtered::<&BackgroundColor, With<Curtain>>();
            assert_eq!(query.single(world).unwrap().0.alpha(), dark);
        }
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
        let (mut app, window) = app();
        let mut small = app.world_mut().get_mut::<Window>(window).unwrap();
        // Also on a display with two physical pixels for each logical one.
        small.resolution.set_scale_factor_override(Some(2.));
        small.resolution.set(MIN_WINDOW.x, MIN_WINDOW.y);
        app.world_mut().write_message(bevy::window::WindowResized {
            window,
            width: MIN_WINDOW.x,
            height: MIN_WINDOW.y,
        });
        app.update();
        let bar = rects(&mut app).0;
        assert_eq!(bar.center().x, MIN_WINDOW.x / 2.);
        assert_eq!(bar.min.y, MIN_WINDOW.y - BAR_HEIGHT);
        let world = app.world_mut();
        let gear = world.query_filtered::<Area, With<Gear>>().single(world);
        let gear = rect(gear.unwrap());
        assert_eq!(gear.max.x, MIN_WINDOW.x - MARGIN + GROW);
        assert_eq!((gear.min.y, gear.max.y), (bar.min.y, bar.max.y));
        assert_eq!(gear.min.x, bar.max.x);
    }

    #[test]
    fn worn_slots_show_a_piece_or_its_ghost_and_the_protection() {
        let (mut app, _) = app();
        app.add_systems(Update, gear);
        let mut shown = |head, body| {
            app.world_mut().resource_mut::<Session>().0.worn = simulation::Worn { head, body };
            app.update();
            let world = app.world_mut();
            let mut icons = world.query::<(&WornIcon, &ImageNode, Area)>();
            let mut icons: Vec<_> = icons
                .iter(world)
                .map(|(icon, image, area)| {
                    let column = image.rect.unwrap().min.x / 16.;
                    (
                        rect(area).center().y,
                        column,
                        image.color == Color::WHITE,
                        icon.0,
                    )
                })
                .collect();
            icons.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!([icons[0].3, icons[1].3], Place::ALL);
            let mut boxes = world.query_filtered::<(Area, &Children), With<Protection>>();
            let (area, children) = boxes.single(world).unwrap();
            let (strip, text) = (rect(area), children[0]);
            let text = world.get::<Text>(text).unwrap().0.clone();
            let text = (strip.height() > 0.).then(|| {
                // In the strip that the camera keeps free.
                assert_eq!(strip.min.y, 600. - HEIGHT);
                text
            });
            ([icons[0].1, icons[1].1], [icons[0].2, icons[1].2], text)
        };
        let text = |t: &str| Some(t.to_string());
        assert_eq!(shown(None, None), ([25., 26.], [false, false], None));
        let (cap, helm) = (Some(Item::HideCap), Some(Item::BoneHelm));
        let vest = Some(Item::HideVest);
        assert_eq!(shown(cap, None), ([25., 26.], [true, false], text("0.5")));
        assert_eq!(shown(cap, vest), ([25., 26.], [true, true], text("1.5")));
        assert_eq!(shown(helm, vest), ([27., 26.], [true, true], text("2")));
        assert_eq!(shown(None, None), ([25., 26.], [false, false], None));
    }

    #[test]
    fn display_follows_the_hotbar() {
        let (mut app, window) = app();
        app.add_systems(Update, show);
        app.update();
        // The parts of a picture, the count, the highlight and the face of one slot.
        let slot = |app: &App, index: usize| {
            let world = app.world();
            let slot = world
                .iter_entities()
                .find(|e| e.get::<Slot>().is_some_and(|s| s.0 == index))
                .unwrap();
            let parts = slot.get::<Children>().unwrap();
            let (icon, amount) = (parts[0], parts[2]);
            let pictures = world.get::<Children>(icon).map(|c| c.to_vec());
            (
                pictures.unwrap_or_default(),
                world.get::<Text>(amount).unwrap().0.clone(),
                slot.get::<Outline>().unwrap().color != Color::NONE,
            )
        };
        let (feeder, count, equipped) = slot(&app, 0);
        assert!(feeder.len() == 1 && !equipped);
        // Two feeders, and one mill, which needs no number.
        assert_eq!((count.as_str(), slot(&app, 1).1.as_str()), ("2", ""));
        let hotbar = &mut app.world_mut().resource_mut::<Session>().0.hotbar;
        hotbar.add(Item::Feeder, 1);
        for (x, left) in [(-3., "2"), (0., "")] {
            let game = &mut app.world_mut().resource_mut::<Session>().0;
            assert!(game.place(catalog::MachineKind::Feeder, Point(x, 0.)));
            app.update();
            assert_eq!(slot(&app, 0).1, left);
        }
        assert_eq!(slot(&app, 2), (vec![], String::new(), false));

        let hotbar = |app: &mut App, change: fn(&mut hotbar::Hotbar)| {
            change(&mut app.world_mut().resource_mut::<Session>().0.hotbar);
            app.update();
        };
        hotbar(&mut app, |h| {
            h.add(Item::Wood, 3);
            h.equip(2);
        });
        let (wood, count, equipped) = slot(&app, 2);
        assert!(wood.len() == 1 && equipped);
        assert_eq!(count, "3");
        assert_eq!(slot(&app, 0).0, feeder);

        hotbar(&mut app, |h| {
            h.add(Item::Wood, 2);
            h.equip(0);
        });
        assert_eq!(slot(&app, 2), (wood.clone(), "5".into(), false));
        assert!(slot(&app, 0).2);

        hotbar(&mut app, |h| {
            h.take(Item::Wood);
        });
        assert_eq!(slot(&app, 2), (vec![], String::new(), false));
        assert!(app.world().get_entity(wood[0]).is_err());

        // A dragged icon is on the cursor and its slot dims, over a lit target.
        let (_, slots) = rects(&mut app);
        let middle = |app: &App| {
            let node = app.world().entity(feeder[0]);
            rect(node.components::<Area>()).center()
        };
        assert_eq!(middle(&app), slots[0].center() + LIFT);
        let faces = |app: &mut App| {
            let world = app.world_mut();
            let mut faces = world.query::<(&Slot, &BackgroundColor)>();
            let mut faces: Vec<_> = faces.iter(world).map(|(s, f)| (s.0, f.0)).collect();
            faces.sort_by_key(|f| f.0);
            faces
        };
        let plain = faces(&mut app);
        let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
        w.set_cursor_position(Some(slots[4].center()));
        let mut drag = app.world_mut().resource_mut::<ItemDrag>();
        drag.hit = Some(4);
        drag.press = Some(Press {
            slot: 0,
            at: slots[0].center(),
            item: Some(Item::Feeder),
            moved: true,
        });
        app.update();
        assert_eq!(middle(&app), slots[4].center());
        let lit = faces(&mut app);
        let changed: Vec<usize> = (0..SLOTS).filter(|&i| lit[i] != plain[i]).collect();
        assert_eq!(changed, [0, 4]);
        assert_ne!(lit[0], lit[4]);
        app.world_mut().resource_mut::<ItemDrag>().press = None;
        app.update();
        assert_eq!(middle(&app), slots[0].center() + LIFT);
        assert_eq!(faces(&mut app), plain);

        hotbar(&mut app, |h| {
            h.add(Item::Planks, 1);
        });
        let (planks, count, _) = slot(&app, 2);
        assert_eq!((planks.len(), count.as_str()), (1, "1"));
    }
}
