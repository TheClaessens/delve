// The panel in which the player crafts, and the button beside the bar that opens it. It has no
// words either. The rules decide what can be made, and this only asks them.
use super::*;
use crate::catalog::Recipe;
use bevy::picking::hover::Hovered;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, Button};
use simulation::Workplace;

// One pixel of the art on screen, as in the pause menu.
const PIXEL: f32 = TILE / 16.;
const FRAME: u32 = 0x302432;
const FACE: u32 = 0x523e48;
const ACCENT: u32 = 0xfff6b6;
const DOWN: u32 = 0x2a1f2a;
// The number of an ingredient that is short.
const SHORT: u32 = 0xe5857a;
// What is lacking or cannot be made.
const DIM: f32 = 0.3;
// The product, as large as a slot of the bar.
const CHOICE: f32 = 60.;
// An ingredient is its icon at twice the size of its art, and the number needed.
const COST_ICON: f32 = 32.;
const COST: f32 = 56.;
// More recipes than this continue in another column, so that the panel fits the smallest window.
const ROWS: u16 = 3;

#[derive(Resource, Default)]
pub struct Crafting {
    // The workplace of the panel on screen.
    pub open: Option<Workplace>,
    // The cursor is on the panel or its button, which hide the world behind them.
    pub covers: bool,
    // Set for the frame in which Escape or right click closes the panel.
    pub cancelled: bool,
}

impl Crafting {
    // The same request again closes the panel, and another one takes its place.
    pub fn toggle(&mut self, workplace: Workplace) {
        self.open = (self.open != Some(workplace)).then_some(workplace);
    }
}

// The panel that is drawn, with the workplace it was drawn for.
#[derive(Component)]
pub struct Panel(Workplace);
// The framed part of the panel, and the button beside the bar.
#[derive(Component, Default, Clone)]
pub struct Board;
#[derive(Component, Default, Clone)]
pub struct Toggle;
// What holds the button in its place.
#[derive(Component)]
pub struct Strip;
// The product button of a recipe.
#[derive(Component, Default, Clone)]
pub struct Choice(pub Item);
// The icon and the number of an ingredient.
#[derive(Component, Default, Clone)]
pub struct Cost(Item, u32);
// What sinks when its button is pressed.
#[derive(Component, Default, Clone)]
pub struct Face;

type Covering = Or<(With<Board>, With<Toggle>)>;

// Runs before anything that acts on these keys or on the cursor.
pub fn keys(
    mut crafting: ResMut<Crafting>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    item_drag: Res<hud::ItemDrag>,
    windows: Query<&Window>,
    areas: Query<hud::Area, Covering>,
) {
    let Ok(window) = windows.single() else { return };
    let cursor = window.cursor_position();
    crafting.covers = cursor.is_some_and(|p| areas.iter().any(|a| hud::rect(a).contains(p)));
    crafting.cancelled = false;
    if !window.focused {
        return;
    }
    // A dragged item is cancelled first.
    let cancel = keys.just_pressed(KeyCode::Escape) || mouse.just_pressed(MouseButton::Right);
    if cancel && crafting.open.is_some() && item_drag.source().is_none() {
        crafting.open = None;
        crafting.cancelled = true;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        crafting.toggle(Workplace::Hands);
    }
}

// The engine's buttons answer every mouse button. Here the right one cancels, and the middle one
// must not spend anything.
fn clicked(mouse: &ButtonInput<MouseButton>) -> bool {
    mouse.just_released(MouseButton::Left)
}

fn worker(assets: &AssetServer) -> ImageNode {
    let Sprite { image, rect, .. } = tile(&assets.load("factory.png"), 0, 10, 1, COST_ICON);
    ImageNode {
        image,
        rect,
        ..default()
    }
}

fn square(size: f32) -> Node {
    Node {
        width: px(size),
        height: px(size),
        ..default()
    }
}

// The button beside the bar, above its left end, with its key in the corner as the slots have.
pub fn spawn(mut commands: Commands, assets: Res<AssetServer>) {
    let strip = commands
        .spawn((
            Strip,
            Node {
                justify_self: JustifySelf::Center,
                align_self: AlignSelf::End,
                margin: UiRect::bottom(px(hud::METER_BOTTOM)),
                width: px(hud::BAR_WIDTH),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    let ImageNode { image, rect, .. } = worker(&assets);
    commands
        .spawn_scene(bsn! {
            Toggle
            Button
            Hovered
            Node {
                width: px(CHOICE),
                height: px(hud::METER_HEIGHT),
                border: px(PIXEL),
                justify_content: JustifyContent::FlexEnd,
                align_items: AlignItems::Center,
            }
            BorderColor::all(rgb(FRAME))
            BackgroundColor(rgb(FACE))
            on(|_: On<Activate>, mouse: Res<ButtonInput<MouseButton>>, mut crafting: ResMut<Crafting>| {
                if clicked(&mouse) {
                    crafting.toggle(Workplace::Hands);
                }
            })
            Children [
                Face
                ImageNode { image: image, rect: rect }
                square(COST_ICON)
                UiTransform::default()
                Pickable::IGNORE
                --
                Text("C")
                TextFont { font_size: px(14.) }
                Node { position_type: PositionType::Absolute, left: px(3.), top: px(1.) }
                Pickable::IGNORE
            ]
        })
        .insert(ChildOf(strip));
}

// The product at the size of the bar, and then what it takes.
fn row(workplace: Workplace, recipe: &Recipe, assets: &AssetServer) -> impl Scene {
    let output = recipe.output.0;
    let (ImageNode { image, rect, .. }, size) = hud::picture(output, assets);
    let costs: Vec<_> = recipe
        .inputs
        .iter()
        .map(|&(item, count)| cost(item, count, assets))
        .collect();
    bsn! {
        Node { column_gap: px(2. * PIXEL), align_items: AlignItems::Center }
        Children [
            Choice(output)
            Button
            Hovered
            Node {
                width: px(CHOICE),
                height: px(CHOICE),
                border: px(PIXEL),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
            }
            BorderColor::all(rgb(FRAME))
            BackgroundColor(rgb(FACE))
            on(move |_: On<Activate>, mouse: Res<ButtonInput<MouseButton>>, mut session: ResMut<Session>| {
                if clicked(&mouse) {
                    session.0.craft(workplace, output);
                }
            })
            Children [
                Face
                ImageNode { image: image, rect: rect }
                square(size)
                UiTransform::default()
                Pickable::IGNORE
            ]
            --
            {costs}
        ]
    }
}

fn cost(item: Item, count: u32, assets: &AssetServer) -> impl Scene {
    let (ImageNode { image, rect, .. }, _) = hud::picture(item, assets);
    let number = count.to_string();
    bsn! {
        Node { width: px(COST), column_gap: px(2.), align_items: AlignItems::Center }
        Children [
            Cost(item, count)
            ImageNode { image: image, rect: rect }
            square(COST_ICON)
            --
            Cost(item, count)
            Text(number)
            TextFont { font_size: px(18.) }
        ]
    }
}

fn panel(commands: &mut Commands, game: &Game, workplace: Workplace, assets: &AssetServer) {
    // At the left edge, in the middle of the room above the bar.
    let column = commands
        .spawn((
            Panel(workplace),
            Node {
                position_type: PositionType::Absolute,
                left: px(hud::MARGIN),
                top: px(0.),
                bottom: px(hud::HEIGHT),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    // Whose list it is.
    let (picture, size) = match workplace {
        Workplace::Hands => (Some(worker(assets)), COST_ICON),
        Workplace::Machine(id) => match game.factory.get(id) {
            Some(machine) => {
                let (picture, size) = hud::picture(machine.kind.spec().item, assets);
                (Some(picture), size)
            }
            None => (None, 0.),
        },
    };
    let board = commands
        .spawn((
            Board,
            ChildOf(column),
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2. * PIXEL),
                padding: px(2. * PIXEL).all(),
                border: px(2. * PIXEL).all(),
                ..default()
            },
            BorderColor::all(rgb(FRAME)),
            BackgroundColor(rgb(FACE)),
        ))
        .id();
    if let Some(picture) = picture {
        commands.spawn((
            ChildOf(board),
            Node {
                justify_content: JustifyContent::Center,
                padding: UiRect::bottom(px(PIXEL)),
                border: UiRect::bottom(px(PIXEL)),
                ..default()
            },
            BorderColor::all(rgb(FRAME)),
            children![(picture, square(size))],
        ));
    }
    let list = commands
        .spawn((
            ChildOf(board),
            Node {
                display: Display::Grid,
                grid_auto_flow: GridAutoFlow::Column,
                grid_template_rows: RepeatedGridTrack::auto(ROWS),
                row_gap: px(2. * PIXEL),
                column_gap: px(4. * PIXEL),
                ..default()
            },
        ))
        .id();
    for recipe in game.recipes_at(workplace) {
        commands
            .spawn_scene(row(workplace, recipe, assets))
            .insert(ChildOf(list));
    }
}

// Draws the panel anew only when it is for another workplace. `refresh` keeps it up to date.
pub fn show(
    mut commands: Commands,
    mut crafting: ResMut<Crafting>,
    session: Res<Session>,
    assets: Res<AssetServer>,
    panels: Query<(Entity, &Panel)>,
) {
    // Walking away from a station or taking it back closes its panel.
    if crafting.open.is_some_and(|at| !session.0.in_reach(at)) {
        crafting.open = None;
    }
    let drawn = panels.iter().next();
    if drawn.map(|(_, panel)| panel.0) == crafting.open {
        return;
    }
    if let Some((entity, _)) = drawn {
        commands.entity(entity).despawn();
    }
    if let Some(workplace) = crafting.open {
        panel(&mut commands, &session.0, workplace, &assets);
    }
}

type Buttons = (
    Entity,
    Option<&'static Choice>,
    &'static Hovered,
    Has<Pressed>,
    Has<InteractionDisabled>,
    &'static mut BorderColor,
    &'static mut BackgroundColor,
    &'static Children,
);

type AnyButton = Or<(With<Choice>, With<Toggle>)>;

// Hover lights the frame and a press darkens the face, as in the pause menu. Dimmed is what
// cannot be made and what is short.
pub fn refresh(
    mut commands: Commands,
    crafting: Res<Crafting>,
    session: Res<Session>,
    panels: Query<&Panel>,
    mut buttons: Query<Buttons, AnyButton>,
    mut faces: Query<(&mut ImageNode, &mut UiTransform), With<Face>>,
    mut icons: Query<(&Cost, &mut ImageNode), Without<Face>>,
    mut numbers: Query<(&Cost, &mut TextColor)>,
) {
    let g = &session.0;
    // The workplace of the panel on screen, which can be the one of the frame before.
    let workplace = panels.iter().next().map(|p| p.0);
    for (entity, choice, hovered, pressed, disabled, mut border, mut face, children) in &mut buttons
    {
        let able = match (choice, workplace) {
            (Some(choice), Some(at)) => g.can_craft(at, choice.0),
            (Some(_), None) => false,
            // The button beside the bar always works.
            (None, _) => true,
        };
        if able == disabled {
            if able {
                commands.entity(entity).remove::<InteractionDisabled>();
            } else {
                commands
                    .entity(entity)
                    .insert(InteractionDisabled)
                    .remove::<Pressed>();
            }
        }
        // The button stays lit while the panel it opens is open.
        let open = choice.is_none() && crafting.open == Some(Workplace::Hands);
        let lit = able && (hovered.get() || pressed) || open;
        border.set_if_neq(BorderColor::all(rgb(if lit { ACCENT } else { FRAME })));
        let pressed = able && pressed;
        face.set_if_neq(BackgroundColor(rgb(if pressed { DOWN } else { FACE })));
        for &child in children {
            if let Ok((mut image, mut at)) = faces.get_mut(child) {
                let color = Color::WHITE.with_alpha(if able { 1. } else { DIM });
                if image.color != color {
                    image.color = color;
                }
                let sunk = Val2::px(0., if pressed { PIXEL } else { 0. });
                at.set_if_neq(UiTransform::from_translation(sunk));
            }
        }
    }
    let short = |cost: &Cost| g.hotbar.count(cost.0) < cost.1;
    for (cost, mut image) in &mut icons {
        let color = Color::WHITE.with_alpha(if short(cost) { DIM } else { 1. });
        if image.color != color {
            image.color = color;
        }
    }
    for (cost, mut color) in &mut numbers {
        color.set_if_neq(TextColor(if short(cost) {
            rgb(SHORT)
        } else {
            Color::WHITE
        }));
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::catalog::MachineKind;
    use dev::scenario::Scenario;
    use dev::script::Run;

    // Plays a script on from a situation, and hands back the run.
    fn run(text: &str) -> Run {
        let scenario = Scenario::parse("test", text);
        let mut run = Run::new(&scenario, None).unwrap();
        run.play(&scenario).unwrap();
        run
    }

    fn then(run: &mut Run, steps: &str) {
        let scenario = Scenario::parse("test", &format!("---\n{steps}"));
        run.play(&scenario).unwrap();
    }

    #[test]
    fn escape_and_right_click_close_the_panel_before_anything_else() {
        run("empty\ngive furnace\n---\n\
             press 1\npress C\nexpect crafting open\n\
             press Escape\nexpect crafting closed\nexpect holding furnace\nexpect running\n\
             press C\nright-click\nexpect crafting closed\nexpect holding furnace\n\
             press C\npress C\nexpect crafting closed\nexpect holding furnace\n\
             press Escape\nexpect holding nothing\nexpect running\n\
             press C\npress Escape\nexpect running\npress Escape\nexpect paused");
    }

    #[test]
    fn the_button_opens_and_closes_the_panel_with_the_left_button_only() {
        run("empty\n---\n\
             click craft\nexpect crafting open\nclick craft\nexpect crafting closed\n\
             click craft\nright-click\nexpect crafting closed\n\
             right-click\nexpect crafting closed");
        // The middle button spends nothing either.
        run(
            "empty\ngive wood 8\n---\npress C\nwait 0.1\npoint recipe:bench\n\
             frame 16000000 +middle-mouse\nframe 16000000 -middle-mouse\nwait 0.1\nexpect wood 8\n\
             click\nexpect wood 0",
        );
    }

    #[test]
    fn a_click_on_the_panel_does_not_reach_the_world() {
        // The feeder and the tree stand where the panel comes.
        let mut run = run(
            "empty\nplayer 0,0\nfeeder -10,2\nmill -6,2\ntree -10,0\ngive axe\ngive furnace\nhold axe\n---\n\
             press C\nwait 0.1",
        );
        let covered = |run: &mut Run, at: Point| {
            let at = run.stage.screen(at).unwrap();
            let world = run.stage.app().world_mut();
            let mut boards = world.query_filtered::<hud::Area, With<Board>>();
            assert!(hud::rect(boards.single(world).unwrap()).contains(at));
        };
        covered(&mut run, Point(-10., 2.));
        covered(&mut run, Point(-10., 0.));
        covered(&mut run, Point(-8., 0.));
        covered(&mut run, Point(-8., 0.));
        then(&mut run, "point -10,0\nexpect cursor default\nclick");
        assert!(run.stage.game().swing.is_none());
        // A belt drag that ends on the panel makes no belt.
        then(&mut run, "drag -6,2 -10,2\nexpect mill belt 0");
        // Nor is a machine set down behind it.
        then(
            &mut run,
            "press 2\nclick -8,0\nexpect furnace 1\nexpect holding furnace",
        );
        // Without the panel the same places take all three.
        then(&mut run, "press Escape\nclick -8,0\nexpect furnace at -8,0");
        then(&mut run, "drag -6,2 -10,2\nexpect mill belt 3");
        then(&mut run, "press 1\nclick -10,0");
        assert!(run.stage.game().swing.is_some());
    }

    // The product buttons that cannot be pressed, and the numbers that are red.
    fn lacking(run: &mut Run) -> (Vec<Item>, usize) {
        let world = run.stage.app().world_mut();
        let mut off = world.query_filtered::<&Choice, With<InteractionDisabled>>();
        let mut off: Vec<Item> = off.iter(world).map(|c| c.0).collect();
        off.sort_by_key(|item| item.name());
        let mut numbers = world.query_filtered::<&TextColor, With<Cost>>();
        let red = numbers.iter(world).filter(|c| c.0 == rgb(SHORT)).count();
        (off, red)
    }

    #[test]
    fn the_rows_follow_the_bar_without_being_built_again() {
        let mut run = run("empty\n---\npress C\nwait 0.1");
        let rows = |run: &mut Run| {
            let world = run.stage.app().world_mut();
            let mut rows = world.query_filtered::<Entity, With<Choice>>();
            rows.iter(world).collect::<Vec<_>>()
        };
        let before = rows(&mut run);
        assert_eq!(before.len(), 3);
        let (off, red) = lacking(&mut run);
        assert_eq!((off.len(), red), (3, 5));
        let give = |run: &mut Run, item, count| {
            let mut session = run.stage.app().world_mut().resource_mut::<Session>();
            assert!(session.0.hotbar.add(item, count));
            then(run, "wait 0.1");
        };
        give(&mut run, Item::Wood, 2);
        give(&mut run, Item::Stone, 2);
        assert_eq!(lacking(&mut run), (vec![Item::Bench, Item::Pickaxe], 2));
        // What cannot be made does not react, and what can be made does.
        then(&mut run, "click recipe:pickaxe\nexpect wood 2");
        then(&mut run, "click recipe:axe\nexpect wood 0\nuntil axe 1");
        assert_eq!(lacking(&mut run).1, 5);
        assert_eq!(rows(&mut run), before);
    }

    fn open(run: &Run) -> Option<Workplace> {
        run.stage.world().resource::<Crafting>().open
    }

    // The station that the open panel belongs to.
    fn station(run: &Run) -> Option<MachineKind> {
        let Some(Workplace::Machine(id)) = open(run) else {
            return None;
        };
        run.stage.game().factory.get(id).map(|m| m.kind)
    }

    #[test]
    fn e_and_c_switch_between_the_lists_and_the_same_key_closes() {
        let mut run = run(
            "empty\nplayer 0,0\nbench -1,0\nanvil 1,1\nfurnace 1,-1\n---\n\
             walk -1,1\npress E",
        );
        assert_eq!(station(&run), Some(MachineKind::Bench));
        then(&mut run, "press C");
        assert_eq!(open(&run), Some(Workplace::Hands));
        then(&mut run, "press E");
        assert_eq!(station(&run), Some(MachineKind::Bench));
        then(&mut run, "press E");
        assert_eq!(open(&run), None);
        // At another station, E switches to its list.
        then(
            &mut run,
            "press E\nwalk 1,2\nexpect crafting closed\npress E",
        );
        assert_eq!(station(&run), Some(MachineKind::Anvil));
        then(
            &mut run,
            "press Escape\nexpect crafting closed\nexpect running",
        );
        // A machine that does not craft is operated as before.
        then(&mut run, "walk 2,-1\npress E\nexpect crafting closed");
    }

    #[test]
    fn e_harvests_under_the_cursor_before_it_opens_a_station_but_not_through_the_panel() {
        run("empty\nplayer 0,0\nbench 1,0\nmushroom 0,-1\n---\n\
             point 0,-1\npress E\nexpect crafting closed\nexpect mushroom 0,-1 felled\n\
             press E\nexpect crafting open");
        // At the edge of the map the panel lies over what is in reach.
        run("empty\nplayer -25,0\nmushroom -26,0\n---\n\
             press C\nwait 0.1\npoint -26,0\npress E\nexpect mushroom -26,0 standing\n\
             press C\nwait 0.1\npress E\nexpect mushroom -26,0 felled");
    }

    #[test]
    fn walking_out_of_reach_closes_the_panel_of_a_station_but_not_of_the_hands() {
        let mut run = run(
            "empty\nplayer 0,0\nbench 1,0\n---\npress E\nexpect crafting open\n\
             walk -0.5,0\nexpect crafting open\nwalk -0.8,0\nexpect crafting closed\n\
             walk 0,0\nexpect crafting closed\npress C\nwalk -4,0\nexpect crafting open",
        );
        assert_eq!(open(&run), Some(Workplace::Hands));
        then(&mut run, "press E");
        assert_eq!(open(&run), Some(Workplace::Hands));
    }

    #[test]
    fn every_list_fits_the_smallest_window() {
        for station in ["bench", "anvil"] {
            let small = hud::MIN_WINDOW.ceil();
            let mut run = run(&format!(
                "empty\nplayer 0,0\n{station} 1,0\n---\nsize {},{}\npress E\nwait 0.1",
                small.x, small.y
            ));
            let world = run.stage.app().world_mut();
            let mut boards = world.query_filtered::<hud::Area, With<Board>>();
            let board = hud::rect(boards.single(world).unwrap());
            assert!(
                board.min.y >= 0. && board.min.x >= 0.,
                "{station} {board:?}"
            );
            assert!(board.max.y <= small.y - hud::HEIGHT, "{station} {board:?}");
            assert!(board.max.x <= small.x, "{station} {board:?}");
        }
    }

    #[test]
    fn taking_a_station_back_closes_its_panel() {
        let mut run = run(
            "empty\nplayer 0,0\nbench 1,0\ngive pickaxe\nhold pickaxe\n---\n\
             press E\nexpect crafting open\nclick 1,0\nwait 0.5\nclick\nwait 0.5\n\
             expect crafting open\nclick\nuntil bench 1\nexpect crafting closed",
        );
        assert_eq!(open(&run), None);
        then(&mut run, "press E\nexpect crafting closed");
    }

    #[test]
    fn the_panel_is_out_of_reach_while_the_game_is_paused() {
        let mut run = run("empty\ngive wood 8\n---\npress C\nwait 0.1\npoint recipe:bench");
        let pause = |run: &mut Run| {
            let next = run.stage.app().world_mut();
            next.resource_mut::<NextState<pause::GameState>>()
                .set(pause::GameState::Paused);
            then(run, "wait 0.1\nexpect paused");
        };
        pause(&mut run);
        then(
            &mut run,
            "click\npress C\nexpect crafting open\nexpect wood 8",
        );
        then(
            &mut run,
            "press Escape\nexpect running\nexpect crafting open\nclick\nexpect wood 0",
        );
    }
}
