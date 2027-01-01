// Pausing, and the panel with the settings that are kept between runs. It has no words in it.
use super::*;
use bevy::picking::hover::Hovered;
use bevy::settings::{ReflectSettingsGroup, SaveSettingsDeferred, SaveSettingsSync, SettingsGroup};
use bevy::ui::Pressed;
use bevy::ui_widgets::{
    Activate, Button, Slider, SliderDragState, SliderPrecision, SliderThumb, SliderValue,
    TrackClick, ValueChange,
};
use bevy::window::{ExitSystems, MonitorSelection, WindowMode};
use sound::Volume;
use std::time::Duration;

// Names the folder of the settings file, so it has to stay the same between versions.
pub const APP_NAME: &str = "io.github.theclaessens.delve";
// A drag on the slider changes the volume every frame, and one write is enough.
const SAVE_DELAY: Duration = Duration::from_millis(500);

const FRAME: u32 = 0x302432;
const FACE: u32 = 0x523e48;
const ACCENT: u32 = 0xfff6b6;
const DOWN: u32 = 0x2a1f2a;
const QUIET: u32 = 0x8f7078;
// One pixel of the art on screen.
const PIXEL: f32 = TILE / 16.;
const BUTTON: f32 = 16. * PIXEL;
const SLIDER_WIDTH: f32 = 54. * PIXEL;
pub const THUMB_WIDTH: f32 = 4. * PIXEL;

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum GameState {
    #[default]
    Playing,
    Paused,
}

#[derive(Resource, SettingsGroup, Reflect, Default)]
#[reflect(Resource, SettingsGroup, Default)]
#[settings_group(group = "screen")]
pub struct ScreenSettings {
    pub fullscreen: bool,
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Control {
    Play,
    Mute,
    Volume,
    Fullscreen,
}

// Twelve art pixels square.
type Picture = [&'static str; 12];

const PLAY: Picture = [
    "............",
    "...##.......",
    "...####.....",
    "...######...",
    "...########.",
    "...#########",
    "...#########",
    "...########.",
    "...######...",
    "...####.....",
    "...##.......",
    "............",
];
const LOUD: Picture = [
    "............",
    ".....#......",
    "....##...#..",
    "...###....#.",
    "######..#..#",
    "######...#.#",
    "######...#.#",
    "######..#..#",
    "...###....#.",
    "....##...#..",
    ".....#......",
    "............",
];
const MUTED: Picture = [
    "............",
    ".....#......",
    "....##......",
    "...###......",
    "######.#...#",
    "######..#.#.",
    "######...#..",
    "######..#.#.",
    "...###.#...#",
    "....##......",
    ".....#......",
    "............",
];
const ENTER_FULLSCREEN: Picture = [
    "####....####",
    "##........##",
    "#.#......#.#",
    "#..........#",
    "............",
    "............",
    "............",
    "............",
    "#..........#",
    "#.#......#.#",
    "##........##",
    "####....####",
];
const LEAVE_FULLSCREEN: Picture = [
    "#..........#",
    ".#..#..#..#.",
    "..#.#..#.#..",
    "...##..##...",
    ".####..####.",
    "............",
    "............",
    ".####..####.",
    "...##..##...",
    "..#.#..#.#..",
    ".#..#..#..#.",
    "#..........#",
];

#[derive(Component)]
struct Icon {
    control: Control,
    shown: Option<Picture>,
}
// The framed box of the slider, which lights up like a button.
#[derive(Component)]
struct SliderFrame;
#[derive(Component)]
struct Fill;

// The development tools can stop the clock too, and then it stays stopped.
#[derive(Resource, Default)]
struct WasStopped(bool);

pub fn plugin(app: &mut App) {
    app.init_state::<GameState>()
        .init_resource::<ScreenSettings>()
        .init_resource::<WasStopped>()
        .add_systems(OnEnter(GameState::Paused), (stop_clock, spawn))
        .add_systems(OnExit(GameState::Paused), resume_clock)
        .add_systems(
            Update,
            (
                // Before anything cancels what Escape would cancel.
                escape.before(crafting::keys).before(play),
                (
                    f11,
                    fullscreen.run_if(resource_changed::<ScreenSettings>),
                    (style, pictures, slider).run_if(in_state(GameState::Paused)),
                    save,
                )
                    .chain(),
            ),
        )
        .add_systems(Last, save_on_exit.after(ExitSystems));
}

// For systems that the pause holds still.
pub fn playing(state: Res<State<GameState>>) -> bool {
    *state.get() == GameState::Playing
}

fn escape(
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
    item_drag: Res<hud::ItemDrag>,
    drag: Res<placement::Drag>,
    session: Res<Session>,
    crafting: Res<crafting::Crafting>,
) {
    if !keys.just_pressed(KeyCode::Escape) || !windows.single().is_ok_and(|w| w.focused) {
        return;
    }
    match state.get() {
        GameState::Paused => next.set(GameState::Playing),
        GameState::Playing
            if item_drag.source().is_none()
                && !drag.can_cancel(session.0.hotbar.held())
                && crafting.open.is_none() =>
        {
            next.set(GameState::Paused)
        }
        GameState::Playing => {}
    }
}

fn stop_clock(mut clock: ResMut<Time<Virtual>>, mut was: ResMut<WasStopped>) {
    was.0 = clock.is_paused();
    clock.pause();
}

fn resume_clock(mut clock: ResMut<Time<Virtual>>, was: Res<WasStopped>) {
    if !was.0 {
        clock.unpause();
    }
}

fn f11(
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
    mut screen: ResMut<ScreenSettings>,
) {
    if keys.just_pressed(KeyCode::F11) && windows.single().is_ok_and(|w| w.focused) {
        screen.fullscreen = !screen.fullscreen;
    }
}

fn fullscreen(screen: Res<ScreenSettings>, mut windows: Query<&mut Window>) {
    let mode = if screen.fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    for mut window in &mut windows {
        if window.mode != mode {
            window.mode = mode;
        }
    }
}

// Only a windowed game has the settings plugin. Without it these commands do nothing.
fn save(mut commands: Commands, volume: Res<Volume>, screen: Res<ScreenSettings>) {
    // Loading the file is not a change to write back.
    if volume.is_changed() && !volume.is_added() || screen.is_changed() && !screen.is_added() {
        commands.queue(SaveSettingsDeferred(SAVE_DELAY));
    }
}

// Closing the window may come before the delay has passed.
fn save_on_exit(mut exit: MessageReader<AppExit>, mut commands: Commands) {
    if exit.read().count() > 0 {
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

fn frame() -> impl Bundle {
    (
        BorderColor::all(rgb(FRAME)),
        BackgroundColor(rgb(FACE)),
        Hovered::default(),
    )
}

fn button(control: Control, align_self: AlignSelf) -> impl Bundle {
    (
        control,
        Button,
        Node {
            height: px(BUTTON),
            min_width: px(BUTTON),
            border: px(PIXEL).all(),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            align_self,
            ..default()
        },
        frame(),
        children![(
            Icon {
                control,
                shown: None,
            },
            Node {
                width: px(12. * PIXEL),
                height: px(12. * PIXEL),
                ..default()
            },
            UiTransform::default(),
            Pickable::IGNORE,
        )],
    )
}

// A part of the slider, placed from the top left.
fn part(left: Val, width: Val, top: f32, height: f32, color: u32) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            left,
            width,
            top: px(top * PIXEL),
            height: px(height * PIXEL),
            ..default()
        },
        BackgroundColor(rgb(color)),
    )
}

fn spawn(mut commands: Commands) {
    let panel = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3. * PIXEL),
                padding: px(3. * PIXEL).all(),
                border: px(2. * PIXEL).all(),
                ..default()
            },
            BorderColor::all(rgb(FRAME)),
            BackgroundColor(rgb(FACE)),
        ))
        .id();
    commands
        .spawn((
            DespawnOnExit(GameState::Paused),
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba_u8(0x14, 0x0e, 0x16, 90)),
            // Over everything else on screen.
            GlobalZIndex(1),
        ))
        .add_child(panel);

    commands
        .spawn((button(Control::Play, AlignSelf::Auto), ChildOf(panel)))
        .observe(|_: On<Activate>, mut next: ResMut<NextState<GameState>>| {
            next.set(GameState::Playing);
        });

    let row = commands
        .spawn((
            Node {
                column_gap: px(3. * PIXEL),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    commands
        .spawn((button(Control::Mute, AlignSelf::Auto), ChildOf(row)))
        .observe(|_: On<Activate>, mut volume: ResMut<Volume>| {
            volume.muted = !volume.muted;
        });
    let slider_frame = commands
        .spawn((
            SliderFrame,
            Node {
                border: px(PIXEL).all(),
                padding: px(2. * PIXEL).horizontal(),
                ..default()
            },
            frame(),
            ChildOf(row),
        ))
        .id();
    commands
        .spawn((
            Control::Volume,
            Slider {
                track_click: TrackClick::Snap,
                ..default()
            },
            SliderPrecision(2),
            Node {
                width: px(SLIDER_WIDTH),
                height: px(BUTTON - 2. * PIXEL),
                ..default()
            },
            ChildOf(slider_frame),
            children![
                (part(px(0.), percent(100), 6., 2., FRAME), Pickable::IGNORE),
                // The room the thumb moves in, so it stays inside at both ends.
                (
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0.),
                        right: px(THUMB_WIDTH),
                        height: percent(100),
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![
                        (Fill, part(px(0.), px(0.), 6., 2., ACCENT), Pickable::IGNORE),
                        (SliderThumb, part(px(0.), px(THUMB_WIDTH), 3., 8., ACCENT)),
                    ],
                ),
            ],
        ))
        .observe(|change: On<ValueChange<f32>>, mut volume: ResMut<Volume>| {
            // Moving the slider asks for sound.
            if volume.level != change.value {
                volume.level = change.value;
                volume.muted = false;
            }
        });

    commands
        .spawn((
            button(Control::Fullscreen, AlignSelf::Center),
            ChildOf(panel),
        ))
        .observe(|_: On<Activate>, mut screen: ResMut<ScreenSettings>| {
            screen.fullscreen = !screen.fullscreen;
        });
}

type Looks = (
    &'static Hovered,
    &'static mut BorderColor,
    &'static mut BackgroundColor,
);
// Only those of this panel. Other buttons have their own looks.
type MenuButton = (With<Button>, With<Control>);
type SliderBox = (With<SliderFrame>, Without<Button>);

// Hover lights the frame, and a press darkens the face and pushes the icon down.
fn style(
    mut buttons: Query<(Looks, Has<Pressed>, &Children), MenuButton>,
    mut icons: Query<&mut UiTransform, With<Icon>>,
    mut slider_frame: Query<(&Hovered, &mut BorderColor), SliderBox>,
    sliders: Query<&SliderDragState>,
) {
    let edge = |lit| BorderColor::all(rgb(if lit { ACCENT } else { FRAME }));
    for ((hovered, mut border, mut face), pressed, children) in &mut buttons {
        border.set_if_neq(edge(hovered.get() || pressed));
        face.set_if_neq(BackgroundColor(rgb(if pressed { DOWN } else { FACE })));
        for &child in children {
            if let Ok(mut t) = icons.get_mut(child) {
                let sunk = Val2::px(0., if pressed { PIXEL } else { 0. });
                if t.translation != sunk {
                    t.translation = sunk;
                }
            }
        }
    }
    let dragging = sliders.iter().any(|s| s.dragging);
    for (hovered, mut border) in &mut slider_frame {
        border.set_if_neq(edge(hovered.get() || dragging));
    }
}

fn pictures(
    mut commands: Commands,
    volume: Res<Volume>,
    screen: Res<ScreenSettings>,
    mut icons: Query<(Entity, &mut Icon)>,
) {
    for (entity, mut icon) in &mut icons {
        let picture = match icon.control {
            Control::Play => PLAY,
            Control::Mute if volume.muted => MUTED,
            Control::Mute => LOUD,
            Control::Fullscreen if screen.fullscreen => LEAVE_FULLSCREEN,
            Control::Fullscreen => ENTER_FULLSCREEN,
            Control::Volume => continue,
        };
        if icon.shown == Some(picture) {
            continue;
        }
        icon.shown = Some(picture);
        commands
            .entity(entity)
            .despawn_children()
            .with_children(|c| {
                for (y, row) in picture.iter().enumerate() {
                    for (x, _) in row.bytes().enumerate().filter(|&(_, cell)| cell == b'#') {
                        c.spawn((
                            part(px(x as f32 * PIXEL), px(PIXEL), y as f32, 1., ACCENT),
                            Pickable::IGNORE,
                        ));
                    }
                }
            });
    }
}

// Shows the volume, which the M key changes too.
fn slider(
    mut commands: Commands,
    volume: Res<Volume>,
    sliders: Query<(Entity, &SliderValue)>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), With<Fill>>,
    mut thumbs: Query<&mut Node, (With<SliderThumb>, Without<Fill>)>,
) {
    // A hand-edited settings file can hold anything.
    let level = volume.level.clamp(0., 1.);
    for (entity, value) in &sliders {
        if value.0 != level {
            commands.entity(entity).insert(SliderValue(level));
        }
    }
    let at = percent(level * 100.);
    for (mut node, mut color) in &mut fills {
        if node.width != at {
            node.width = at;
        }
        color.set_if_neq(BackgroundColor(rgb(if volume.muted {
            QUIET
        } else {
            ACCENT
        })));
    }
    for mut node in &mut thumbs {
        if node.left != at {
            node.left = at;
        }
    }
}
