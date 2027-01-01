// Food in the hand.
use super::*;

const HELD_SIZE: f32 = 30.;

#[derive(Component)]
pub struct HeldFood;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, carry.after(draw));
}

pub fn held_food() -> impl Bundle {
    (
        HeldFood,
        Sprite::default(),
        Transform::default(),
        Visibility::Hidden,
    )
}

// Food in the hand shows that a click eats it.
fn carry(
    session: Res<Session>,
    assets: Res<AssetServer>,
    workers: Query<&Sprite, (With<Worker>, Without<HeldFood>)>,
    mut food: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<HeldFood>>,
) {
    let left = workers.single().is_ok_and(|s| s.flip_x);
    let held = session.0.hotbar.held().filter(|i| i.food().is_some());
    for (mut sprite, mut t, mut visible) in &mut food {
        visible.set_if_neq(if held.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let Some(item) = held else { continue };
        *sprite = Sprite {
            custom_size: Some(Vec2::splat(HELD_SIZE)),
            ..hud::icon_tile(item, &assets)
        };
        t.translation = Vec3::new(if left { -20. } else { 20. }, -12., 0.05);
    }
}
