// How machines show what they hold, what they do and what is ready.
use super::*;
use crate::catalog::MachineKind;
use crate::factory::{Factory, Machine};

const HEIGHT: f32 = 50.;
const MIN_WIDTH: f32 = 102.;
// An input slot, and how far apart they are.
const WELL: Vec2 = Vec2::new(66., 36.);
const WELL_ICON: f32 = 28.;
const PITCH: f32 = 70.;
// The room for a product and its count.
const OUTPUT: f32 = 76.;

// The fire in the mouth of a machine. Like the parts below, it has the machine's id.
#[derive(Component)]
struct Flame(u32);
#[derive(Component)]
struct Progress {
    machine: u32,
    width: f32,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Amount {
    Stock(Item),
    Ready(Item),
}
#[derive(Component, Clone, Copy)]
pub struct Count {
    pub machine: u32,
    pub of: Amount,
}
// The picture in an input slot, dimmed while the slot is empty.
#[derive(Component)]
struct Ingredient(Count);
// What floats beside a machine. `panels` draws it, again each time it has to show other items.
#[derive(Component)]
#[require(Transform, Visibility)]
pub struct Panel {
    machine: u32,
    // The input slots and the products that are drawn.
    drawn: Option<(Vec<Item>, Vec<Item>)>,
}

impl Panel {
    pub fn new(machine: u32) -> Self {
        let drawn = None;
        Self { machine, drawn }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (burn, progress, ingredients)
            .after(placement::redraw)
            .run_if(pause::playing),
    );
}

pub fn body(kind: MachineKind, assets: &AssetServer) -> Sprite {
    Sprite {
        custom_size: Some(Vec2::splat(MACHINE_SIZE)),
        ..hud::icon_tile(kind.spec().item, assets)
    }
}

// What sits on the body: a saw blade, or a fire that burns while it works.
pub fn front(c: &mut ChildSpawnerCommands, kind: MachineKind, machine: u32, assets: &AssetServer) {
    match kind {
        MachineKind::Feeder | MachineKind::Bench | MachineKind::Anvil => {}
        MachineKind::Mill => {
            let gear = tile(&assets.load("factory.png"), 6, 9, 1, 32.);
            c.spawn((gear, Transform::from_xyz(0., 10., 0.05)));
        }
        MachineKind::Stove | MachineKind::Furnace => flame(c, machine),
    }
}

// Drawn from blocks in the size of the machine's pixels.
fn flame(c: &mut ChildSpawnerCommands, machine: u32) {
    c.spawn((
        Flame(machine),
        Transform::from_xyz(0., -24., 0.06),
        Visibility::Hidden,
    ))
    .with_children(|c| {
        for (w, h, y, color) in [
            (20., 8., 4., 0xe8542f),
            (12., 16., 8., 0xff8a3c),
            (4., 24., 12., 0xff8a3c),
            (12., 4., 4., 0xffe08a),
            (4., 12., 6., 0xffe08a),
        ] {
            c.spawn((
                block(w, h, color),
                Transform::from_xyz(0., y, y * h / 10000.),
            ));
        }
    });
}

// A feeder has a slot for each kind that waits in it. The others show a slot for each input
// while they have no belt, because on a belt the cargo is in sight.
fn slots(factory: &Factory, machine: u32) -> Vec<Item> {
    let Some(Machine { kind, stock, .. }) = factory.get(machine) else {
        return vec![];
    };
    if kind.feeds_belts() {
        stock.stacks().iter().map(|s| s.item).collect()
    } else if factory.belt_at(machine).is_some() {
        vec![]
    } else {
        kind.inputs().collect()
    }
}

// The products that the panel shows: all that are ready, else the one being made, else the one of
// the first recipe.
fn products(machine: &Machine) -> Vec<Item> {
    let ready: Vec<Item> = machine.ready.stacks().iter().map(|s| s.item).collect();
    if !ready.is_empty() {
        return ready;
    }
    let first = machine.kind.processed().first().map(|r| r.output.0);
    machine.working.or(first).into_iter().collect()
}

pub fn counter(count: Count, x: f32) -> impl Bundle {
    (
        count,
        Text2d::new("0"),
        TextFont {
            font_size: FontSize::Px(20.),
            ..default()
        },
        Transform::from_xyz(x, 0., 4.),
    )
}

pub fn panels(
    mut commands: Commands,
    session: Res<Session>,
    assets: Res<AssetServer>,
    mut panels: Query<(Entity, &mut Panel, &mut Transform)>,
) {
    let factory = &session.0.factory;
    for (entity, mut panel, mut place) in &mut panels {
        let Some(machine) = factory.get(panel.machine) else {
            commands.entity(entity).despawn();
            continue;
        };
        let (slots, outputs) = (slots(factory, panel.machine), products(machine));
        let same = |(s, o): &(Vec<Item>, Vec<Item>)| *s == slots && *o == outputs;
        if panel.drawn.as_ref().is_some_and(same) {
            continue;
        }
        let content = slots.len() as f32 * PITCH + outputs.len() as f32 * OUTPUT;
        let least = if outputs.is_empty() { 0. } else { MIN_WIDTH };
        let width = (content + 4.).max(least);
        let occupied: Vec<Point> = factory.tiles().collect();
        place.translation = placement::panel_position(machine.at, width, &occupied).extend(100.);
        let mut drawn = commands.entity(entity);
        drawn.despawn_related::<Children>();
        // A feeder with nothing in it has no panel.
        if content > 0. {
            drawn.with_children(|c| {
                draw_panel(c, &assets, panel.machine, &slots, &outputs, content, width)
            });
        }
        panel.drawn = Some((slots, outputs));
    }
}

// The slots from left to right, then the products, over a bar with its progress.
fn draw_panel(
    c: &mut ChildSpawnerCommands,
    assets: &AssetServer,
    machine: u32,
    slots: &[Item],
    outputs: &[Item],
    content: f32,
    width: f32,
) {
    let icon = |item: Item, size: f32| Sprite {
        custom_size: Some(Vec2::splat(size)),
        ..hud::icon_tile(item, assets)
    };
    c.spawn((block(width, HEIGHT, 0x302432), Transform::default()));
    c.spawn((
        block(width - 4., HEIGHT - 6., 0x523e48),
        Transform::from_xyz(0., 0., 1.),
    ));
    let mut left = -content / 2.;
    for &item in slots {
        let x = left + PITCH / 2.;
        let count = Count {
            machine,
            of: Amount::Stock(item),
        };
        c.spawn((
            block(WELL.x, WELL.y, 0x302432),
            Transform::from_xyz(x, 0., 2.),
        ));
        c.spawn((
            Ingredient(count),
            icon(item, WELL_ICON),
            Transform::from_xyz(x - 15., 0., 3.),
        ));
        c.spawn(counter(count, x + 16.));
        left += PITCH;
    }
    if outputs.is_empty() {
        return;
    }
    for &output in outputs {
        let count = Count {
            machine,
            of: Amount::Ready(output),
        };
        c.spawn((icon(output, 32.), Transform::from_xyz(left + 20., 0., 2.)));
        c.spawn(counter(count, left + 54.));
        left += OUTPUT;
    }
    c.spawn((
        block(width, 7., 0x302432),
        Transform::from_xyz(0., -28., 0.),
    ));
    c.spawn((
        Progress {
            machine,
            width: width - 6.,
        },
        block(width - 6., 4., 0xffc653),
        Transform::default(),
        Visibility::Hidden,
    ));
}

fn burn(
    session: Res<Session>,
    time: Res<Time>,
    mut flames: Query<(&Flame, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    for (flame, mut shape, mut visible) in &mut flames {
        let Some(machine) = session.0.factory.get(flame.0) else {
            continue;
        };
        visible.set_if_neq(if machine.working.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // Two waves that do not line up, so the fire never looks like a loop.
        shape.scale.y = 1. + 0.14 * (t * 17.).sin() + 0.1 * (t * 29.).sin();
    }
}

fn progress(session: Res<Session>, mut bars: Query<(&Progress, &mut Transform, &mut Visibility)>) {
    for (bar, mut t, mut visible) in &mut bars {
        let Some(machine) = session.0.factory.get(bar.machine) else {
            continue;
        };
        let fraction = machine.progress();
        t.scale.x = fraction;
        t.translation = Vec3::new((fraction - 1.) * bar.width / 2., -28., 1.);
        visible.set_if_neq(if fraction > 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn amount(machine: &Machine, of: Amount) -> u32 {
    match of {
        Amount::Stock(item) => machine.stock.count(item),
        Amount::Ready(item) => machine.ready.count(item),
    }
}

fn ingredients(session: Res<Session>, mut icons: Query<(&Ingredient, &mut Sprite)>) {
    for (Ingredient(count), mut sprite) in &mut icons {
        let Some(machine) = session.0.factory.get(count.machine) else {
            continue;
        };
        let empty = amount(machine, count.of) == 0;
        let color = Color::WHITE.with_alpha(if empty { 0.3 } else { 1. });
        if sprite.color != color {
            sprite.color = color;
        }
    }
}

pub fn counts(session: Res<Session>, mut labels: Query<(&Count, &mut Text2d)>) {
    for (count, mut label) in &mut labels {
        let Some(machine) = session.0.factory.get(count.machine) else {
            continue;
        };
        let value = amount(machine, count.of).to_string();
        if label.0 != value {
            label.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::test_game;

    #[test]
    fn a_machine_shows_its_input_slots_while_no_belt_reaches_it() {
        let mut game = test_game();
        assert_eq!(slots(&game.factory, 1), [Item::Wood]);
        game.factory.connect(0, 1, simulation::test_route());
        assert_eq!(slots(&game.factory, 1), []);
        game.factory.belts.clear();
        assert_eq!(slots(&game.factory, 1), [Item::Wood]);
    }

    #[test]
    fn the_parts_of_a_machine_that_is_gone_are_skipped_and_its_panel_goes() {
        let mut game = test_game();
        game.factory.machines[1].working = Some(Item::Planks);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Session(game, None))
            .add_systems(
                Update,
                (panels, burn, progress, ingredients, counts).chain(),
            );
        let panel = app.world_mut().spawn(Panel::new(1)).id();
        app.world_mut()
            .spawn((Flame(1), Transform::default(), Visibility::Hidden));
        app.update();
        assert!(app.world().get::<Children>(panel).is_some());
        app.world_mut()
            .resource_mut::<Session>()
            .0
            .factory
            .remove(1);
        app.update();
        assert!(app.world().get_entity(panel).is_err());
        let world = app.world_mut();
        assert_eq!(world.query::<&Count>().iter(world).count(), 0);
    }

    #[test]
    fn a_stove_shows_each_product_that_is_ready() {
        let mut game = test_game();
        game.factory.place(MachineKind::Stove, Point(0., 3.));
        let id = game.factory.machines[2].id;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Session(game, None))
            .add_systems(Update, panels);
        app.world_mut().spawn(Panel::new(id));
        let mut shown = |working, ready: &[Item]| {
            let stove = &mut app.world_mut().resource_mut::<Session>().0.factory.machines[2];
            stove.working = working;
            stove.ready = default();
            for &item in ready {
                stove.ready.add(item, 1);
            }
            app.update();
            let world = app.world_mut();
            let mut counts = world.query::<(&Count, &Transform)>();
            let ready = counts.iter(world).filter_map(|(c, t)| match c.of {
                Amount::Ready(item) => Some((item, t.translation.x)),
                Amount::Stock(_) => None,
            });
            let mut ready: Vec<(Item, f32)> = ready.collect();
            ready.sort_by(|a, b| a.1.total_cmp(&b.1));
            assert!(ready.windows(2).all(|p| p[1].1 - p[0].1 >= OUTPUT));
            ready.into_iter().map(|r| r.0).collect::<Vec<_>>()
        };
        let (stew, roast) = (Item::Stew, Item::Roast);
        assert_eq!(shown(None, &[]), [stew]);
        assert_eq!(shown(Some(roast), &[]), [roast]);
        assert_eq!(shown(Some(roast), &[stew]), [stew]);
        assert_eq!(shown(None, &[stew, roast]), [stew, roast]);
        assert_eq!(shown(Some(stew), &[roast]), [roast]);
    }

    #[test]
    fn a_feeder_shows_a_slot_for_each_kind_in_it_and_nothing_while_empty() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Session(test_game(), None))
            .add_systems(Update, (panels, counts).chain());
        let panel = app.world_mut().spawn(Panel::new(0)).id();
        let mut shown = |stock: &[(Item, u32)]| {
            let mut game = test_game();
            for &(item, count) in stock {
                game.factory.machines[0].stock.add(item, count);
            }
            app.world_mut().resource_mut::<Session>().0 = game;
            app.update();
            let world = app.world_mut();
            let parts = world.get::<Children>(panel).map_or(0, |c| c.len());
            let mut labels: Vec<(f32, String)> = world
                .query_filtered::<(&Transform, &Text2d), With<Count>>()
                .iter(world)
                .map(|(t, text)| (t.translation.x, text.0.clone()))
                .collect();
            labels.sort_by(|a, b| a.0.total_cmp(&b.0));
            let labels: Vec<String> = labels.into_iter().map(|l| l.1).collect();
            (parts, labels.join(" "))
        };
        assert_eq!(shown(&[]), (0, String::new()));
        assert_eq!(shown(&[(Item::Stone, 2)]).1, "2");
        let three = [(Item::Stone, 2), (Item::Wood, 5), (Item::BronzeOre, 7)];
        assert_eq!(shown(&three).1, "2 5 7");
        // The one in front is gone and the others move up.
        assert_eq!(shown(&three[1..]).1, "5 7");
        assert_eq!(shown(&[]), (0, String::new()));
    }
}
