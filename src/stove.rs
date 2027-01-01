// How the stove shows what it needs, what it does and what is ready.
use super::*;
use simulation::COOK;

pub const PANEL_WIDTH: f32 = 220.;
// An input slot, and the middle of each.
const WELL: Vec2 = Vec2::new(66., 36.);
const WELLS: [(Item, Count, f32); 2] = [
    (Item::Wood, Count::StoveWood, -72.),
    (Item::Mushroom, Count::StoveMushrooms, -2.),
];

#[derive(Component)]
pub struct Flame;
#[derive(Component)]
pub struct CookProgress;
// The picture in an input slot, dimmed while the slot is empty.
#[derive(Component)]
pub struct Ingredient(Count);

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (burn, progress, ingredients)
            .after(placement::pointer)
            .run_if(pause::playing),
    );
}

// The fire in its mouth, drawn from blocks in the size of the machine's pixels.
pub fn flame(c: &mut ChildSpawnerCommands) {
    c.spawn((
        Flame,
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

pub fn panel(commands: &mut Commands, assets: &AssetServer, at: Vec3) -> Entity {
    let icon = |item: Item, size: f32| Sprite {
        custom_size: Some(Vec2::splat(size)),
        ..hud::icon_tile(item, assets)
    };
    let w = PANEL_WIDTH;
    commands
        .spawn((block(w, 50., 0x302432), Transform::from_translation(at)))
        .with_children(|c| {
            c.spawn((
                block(w - 4., 44., 0x523e48),
                Transform::from_xyz(0., 0., 1.),
            ));
            for (item, count, x) in WELLS {
                c.spawn((
                    block(WELL.x, WELL.y, 0x302432),
                    Transform::from_xyz(x, 0., 2.),
                ));
                c.spawn((
                    Ingredient(count),
                    icon(item, 28.),
                    Transform::from_xyz(x - 15., 0., 3.),
                ));
                c.spawn(counter(count, x + 16., 0.));
            }
            c.spawn((icon(Item::Stew, 30.), Transform::from_xyz(56., 0., 2.)));
            c.spawn(counter(Count::Stews, 88., 0.));
            c.spawn((block(w, 7., 0x302432), Transform::from_xyz(0., -28., 0.)));
            c.spawn((
                CookProgress,
                block(w - 6., 4., 0xffc653),
                Transform::default(),
                Visibility::Hidden,
            ));
        })
        .id()
}

fn burn(
    session: Res<Session>,
    time: Res<Time>,
    mut flames: Query<(&mut Transform, &mut Visibility), With<Flame>>,
) {
    let t = time.elapsed_secs();
    for (mut flame, mut visible) in &mut flames {
        visible.set_if_neq(if session.0.stove.cooking {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // Two waves that do not line up, so the fire never looks like a loop.
        flame.scale.y = 1. + 0.14 * (t * 17.).sin() + 0.1 * (t * 29.).sin();
    }
}

fn progress(
    session: Res<Session>,
    mut bars: Query<(&mut Transform, &mut Visibility), With<CookProgress>>,
) {
    let fraction = session.0.stove.elapsed / COOK;
    for (mut t, mut visible) in &mut bars {
        t.scale.x = fraction;
        t.translation = Vec3::new((fraction - 1.) * (PANEL_WIDTH - 6.) / 2., -28., 1.);
        visible.set_if_neq(if fraction > 0. {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn ingredients(session: Res<Session>, mut icons: Query<(&Ingredient, &mut Sprite)>) {
    let stove = &session.0.stove;
    for (ingredient, mut sprite) in &mut icons {
        let count = match ingredient.0 {
            Count::StoveWood => stove.wood,
            _ => stove.mushrooms,
        };
        let color = Color::WHITE.with_alpha(if count > 0 { 1. } else { 0.3 });
        if sprite.color != color {
            sprite.color = color;
        }
    }
}
