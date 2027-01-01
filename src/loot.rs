// How loot looks: thrown from a felled tree, bobbing on the ground and flying to the player.
// `Game` decides where it lies and when it moves.
use super::*;
use simulation::{Loot, TOSS};
use std::collections::HashSet;

// How high a log is thrown, in tiles.
const HOP: f32 = 0.7;

#[derive(Component)]
pub struct LootSprite(u32);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (spawn, show).chain().after(placement::pointer));
}

fn spawn(
    mut commands: Commands,
    session: Res<Session>,
    assets: Res<AssetServer>,
    sprites: Query<&LootSprite>,
) {
    let drawn: HashSet<u32> = sprites.iter().map(|s| s.0).collect();
    for loot in session.0.drops.iter().filter(|l| !drawn.contains(&l.id)) {
        commands
            .spawn((
                LootSprite(loot.id),
                Transform::default(),
                Visibility::Hidden,
            ))
            .with_children(|c| hud::icon(c, loot.item, &assets));
    }
}

fn show(
    mut commands: Commands,
    session: Res<Session>,
    time: Res<Time>,
    mut sprites: Query<(Entity, &LootSprite, &mut Transform, &mut Visibility)>,
) {
    let g = &session.0;
    for (entity, sprite, mut t, mut visible) in &mut sprites {
        let Some(loot) = g.drops.iter().find(|l| l.id == sprite.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        // Until the tree is down, its logs are still in it.
        visible.set_if_neq(if loot.wait > TOSS {
            Visibility::Hidden
        } else {
            Visibility::Visible
        });
        *t = pose(loot, pos(g.player), time.elapsed_secs());
    }
}

fn pose(loot: &Loot, player: Vec2, now: f32) -> Transform {
    let lies = pos(loot.at);
    let (at, turn, size) = if loot.wait > 0. {
        let left = (loot.wait / TOSS).min(1.);
        let up = 4. * HOP * TILE * left * (1. - left);
        let side = if loot.id.is_multiple_of(2) { 1. } else { -1. };
        let at = lies.lerp(pos(loot.from), left) + Vec2::Y * up;
        (at, side * left * std::f32::consts::PI, 1.)
    } else if loot.speed > 0. {
        // Shrinks into the player.
        let near = (lies.distance(player) / TILE).clamp(0.5, 1.);
        (lies, 0., near)
    } else {
        // Each piece bobs in its own time.
        let bob = (now * 4. + loot.id as f32 * 1.7).sin() * 3.;
        (lies + Vec2::Y * bob, 0., 1.)
    };
    Transform {
        // The icon sits two layers above this, just under a worker on the same row.
        translation: at.round().extend(48.4 - loot.at.1),
        rotation: Quat::from_rotation_z(turn),
        scale: Vec2::splat(size).extend(1.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_flies_up_from_the_tree_and_lands_where_it_lies() {
        let log = |wait, speed| Loot {
            at: Point(1., 0.),
            wait,
            speed,
            ..default()
        };
        let at = |loot: &Loot| pose(loot, Vec2::ZERO, 0.).translation.truncate();
        assert_eq!(at(&log(TOSS, 0.)), Vec2::ZERO);
        assert!(at(&log(TOSS / 2., 0.)).y > TILE / 2.);
        assert!(at(&log(0.001, 0.)).distance(pos(Point(1., 0.))) <= 1.);
        // Full size on the ground, and smaller near the player.
        assert_eq!(pose(&log(0., 0.), Vec2::ZERO, 0.).scale.x, 1.);
        let close = pos(Point(0.6, 0.));
        assert_eq!(pose(&log(0., 9.), close, 0.).scale.x, 0.5);
    }
}
