// How mushrooms look where they grow and in the hand. `Game` decides what can be picked.
use super::*;

// Seconds before they are back that new mushrooms show.
const SPROUT: f32 = 12.;
// Their size just before they can be picked.
const YOUNG: f32 = 0.55;
const HELD_SIZE: f32 = 30.;

#[derive(Component)]
pub struct PatchSprite(usize);
#[derive(Component)]
pub struct HeldFood;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (grow.after(play), carry.after(draw)));
}

pub fn bundle(index: usize, patch: &simulation::Patch, assets: &AssetServer) -> impl Bundle {
    let p = pos(patch.at);
    (
        PatchSprite(index),
        hud::icon_tile(Item::Mushroom, assets),
        // Behind a worker on the same row.
        Transform::from_xyz(p.x, p.y, 49.9 - patch.at.1),
    )
}

pub fn held_food() -> impl Bundle {
    (
        HeldFood,
        Sprite::default(),
        Transform::default(),
        Visibility::Hidden,
    )
}

fn size(cooldown: f32) -> f32 {
    if cooldown == 0. {
        1.
    } else {
        YOUNG * (1. - cooldown / SPROUT).max(0.)
    }
}

fn grow(session: Res<Session>, mut patches: Query<(&PatchSprite, &mut Transform)>) {
    for (patch, mut t) in &mut patches {
        let size = Vec3::splat(size(session.0.patches[patch.0].cooldown));
        if t.scale != size {
            t.scale = size;
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::RESPROUT;

    #[test]
    fn mushrooms_vanish_when_picked_and_stay_small_until_they_are_back() {
        assert_eq!(size(RESPROUT), 0.);
        assert!(size(SPROUT / 2.) > 0. && size(0.01) < 0.6);
        assert_eq!(size(0.), 1.);
    }
}
