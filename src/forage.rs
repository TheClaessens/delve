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
    let Ok(worker) = workers.single() else {
        return;
    };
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
            // It flashes and blinks with the worker.
            color: worker.color,
            ..hud::icon_tile(item, &assets)
        };
        t.translation = Vec3::new(if worker.flip_x { -20. } else { 20. }, -12., 0.05);
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::dev::stage::{FRAME, Stage};

    #[test]
    fn food_in_the_hand_flashes_and_blinks_with_the_worker() {
        let mut game = Game::default();
        game.hotbar.add(Item::Mushroom, 1);
        game.hotbar.equip(0);
        (game.hurt, game.safe) = (2., SAFE);
        let mut stage = Stage::new(game, false).unwrap();
        let mut seen: Vec<Color> = vec![];
        for _ in 0..60 {
            stage.frame(FRAME, vec![]);
            let world = stage.app().world_mut();
            let mut food = world.query_filtered::<&Sprite, With<HeldFood>>();
            let food = food.single(world).unwrap().color;
            let mut worker = world.query_filtered::<&Sprite, With<Worker>>();
            assert_eq!(food, worker.single(world).unwrap().color);
            if !seen.contains(&food) {
                seen.push(food);
            }
        }
        // Red, faint and as usual.
        assert_eq!(seen.len(), 3);
    }
}
