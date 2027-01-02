// How enemies look: each is one picture that hops, trots or walks. `Game` decides where they are
// and what they do. The motion follows from the clock and from that, so a pause freezes it.
use super::*;
use catalog::EnemyKind;
use enemies::{Facing, Mind};
use std::collections::HashSet;
use std::f32::consts::PI;

// How fast an enemy gets into its stride and comes to rest again, each second.
const SETTLE: f32 = 7.;

// Seconds that a hit enemy is white, and that a slain one takes to shrink away.
const FLASH: f32 = 0.12;
const FADE: f32 = 0.3;
// How fast it flies then, in pixels each second.
const THROWN: f32 = 150.;
// Bright enough to turn all of the art but its outline white.
const WHITE_HOT: Color = Color::linear_rgb(9., 9., 9.);

// The id of an enemy.
#[derive(Component)]
pub struct EnemySprite(pub u32);

// The damage that the sprite has shown, and the seconds left of the flash for the last hit.
#[derive(Component)]
struct Hit {
    hurt: f32,
    flash: f32,
}

// A slain enemy is gone from the game. Its sprite flies on and shrinks away.
#[derive(Component)]
struct Fading {
    age: f32,
    speed: Vec2,
}

// From 0 at rest to 1 in full stride. Without it, one that stops in mid-air would snap down.
#[derive(Component, Default)]
struct Stride(f32);

#[derive(Clone, Copy)]
enum Gait {
    Hop,
    // On four legs.
    Trot,
    // Upright, like the worker.
    Walk,
}

// The cell in the sheet, where all of them face right, and how it moves.
fn look(kind: EnemyKind) -> (u32, Gait) {
    match kind {
        EnemyKind::Slime => (12, Gait::Hop),
        EnemyKind::Boar => (13, Gait::Trot),
        EnemyKind::Goblin => (14, Gait::Walk),
        EnemyKind::Wolf => (15, Gait::Trot),
        EnemyKind::Skeleton => (16, Gait::Walk),
    }
}

// The colors of what flies off when it is hit.
pub fn splinters(kind: EnemyKind) -> [u32; 3] {
    match kind {
        EnemyKind::Slime => [0xa7e07f, 0x84c669, 0x479f4a],
        EnemyKind::Boar => [0xeaa56c, 0xbd6c4a, 0x763b36],
        EnemyKind::Goblin => [0x84c669, 0x479f4a, 0xbd6c4a],
        EnemyKind::Wolf => [0xc0cbdc, 0x8b9bb4, 0x5a6988],
        EnemyKind::Skeleton => [0xffffff, 0xc0cbdc, 0x8b9bb4],
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (spawn, show, fade).chain().after(placement::pointer),
    );
}

fn spawn(
    mut commands: Commands,
    session: Res<Session>,
    assets: Res<AssetServer>,
    sprites: Query<&EnemySprite>,
) {
    let drawn: HashSet<u32> = sprites.iter().map(|s| s.0).collect();
    let enemies = session.0.enemies.list.iter();
    for enemy in enemies.filter(|e| !drawn.contains(&e.id)) {
        commands.spawn((
            EnemySprite(enemy.id),
            Stride::default(),
            Hit {
                hurt: enemy.hurt,
                flash: 0.,
            },
            tile(&assets.load("delve.png"), look(enemy.kind).0, 0, 1, TILE),
            // It stands on the bottom row, and squashes toward it.
            Anchor::BOTTOM_CENTER,
            Transform::default(),
        ));
    }
}

fn show(
    mut commands: Commands,
    session: Res<Session>,
    time: Res<Time>,
    zoom: Res<zoom::Zoom>,
    mut sprites: Query<(
        Entity,
        &EnemySprite,
        &mut Stride,
        &mut Hit,
        &mut Sprite,
        &mut Transform,
    )>,
) {
    for (entity, shown, mut stride, mut hit, mut sprite, mut t) in &mut sprites {
        let mut enemies = session.0.enemies.list.iter();
        let Some(enemy) = enemies.find(|e| e.id == shown.0) else {
            let mut entity = commands.entity(entity);
            let away = t.translation.xy() - pos(session.0.player);
            entity.remove::<EnemySprite>().insert(Fading {
                age: 0.,
                speed: away.normalize_or_zero() * THROWN,
            });
            sprite.color = WHITE_HOT;
            continue;
        };
        if enemy.hurt > hit.hurt {
            hit.flash = FLASH;
        } else {
            hit.flash -= time.delta_secs();
        }
        hit.hurt = enemy.hurt;
        sprite.color = if hit.flash > 0. {
            WHITE_HOT
        } else {
            Color::WHITE
        };
        let goal = match enemy.mind {
            Mind::Idle { .. }
            | Mind::WindUp { .. }
            | Mind::Strike { .. }
            | Mind::Rest { .. }
            | Mind::Stunned { .. } => 0.,
            Mind::Roam { .. } | Mind::Hunt { .. } => 1.,
        };
        stride.0 = stride.0.move_towards(goal, SETTLE * time.delta_secs());
        // Each moves in its own time.
        let (lift, scale) = pose(
            look(enemy.kind).1,
            stride.0,
            time.elapsed_secs(),
            enemy.id as f32 * 1.7,
        );
        let foot = pos(enemy.at) + Vec2::Y * (lift - TILE / 2.);
        sprite.flip_x = enemy.facing == Facing::Left;
        // Just under a worker on the same row.
        t.translation = zoom.snap(foot).extend(50.4 - enemy.at.1);
        t.scale = scale.extend(1.);
    }
}

fn fade(
    mut commands: Commands,
    time: Res<Time>,
    mut sprites: Query<(Entity, &mut Fading, &mut Transform)>,
) {
    for (entity, mut fading, mut t) in &mut sprites {
        let left = |age: f32| 1. - (age / FADE).powi(2);
        let before = left(fading.age);
        fading.age += time.delta_secs();
        if fading.age >= FADE {
            commands.entity(entity).despawn();
            continue;
        }
        t.scale *= Vec2::splat(left(fading.age) / before).extend(1.);
        t.translation += (fading.speed * time.delta_secs()).extend(0.);
    }
}

// How high it is off the ground, and how far it is stretched.
fn pose(gait: Gait, stride: f32, now: f32, offset: f32) -> (f32, Vec2) {
    let bounce = |rate: f32| (now * rate + offset).sin().abs();
    let (lift, squash) = match gait {
        Gait::Hop => {
            let up = bounce(1.7 * PI);
            // Flat while it touches the ground and a little long in the air.
            (up * 13., 0.28 * (1. - up).powi(2) - 0.06 * up)
        }
        Gait::Trot => (bounce(16.) * 5., 0.),
        Gait::Walk => (bounce(12.) * 4., 0.),
    };
    let breath = (now * 2.6 + offset).sin() * 0.03;
    let squash = squash * stride + breath * (1. - stride);
    (lift * stride, Vec2::new(1. + squash * 0.7, 1. - squash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_enemy_only_leaves_the_ground_while_it_moves() {
        for kind in EnemyKind::ALL {
            let gait = look(kind).1;
            let all = |stride| (0..120).map(move |i| pose(gait, stride, i as f32 / 60., 1.7));
            assert!(all(0.).all(|(lift, _)| lift == 0.), "{kind:?}");
            // It breathes, barely.
            assert!(all(0.).any(|(_, scale)| scale.y != 1.), "{kind:?}");
            assert!(all(0.).all(|(_, scale)| (scale.y - 1.).abs() < 0.05));
            let highest = all(1.).map(|(lift, _)| lift).fold(0., f32::max);
            assert!(highest > 3., "{kind:?}");
        }
    }

    #[test]
    fn every_kind_has_a_picture_of_its_own() {
        let cells: HashSet<u32> = EnemyKind::ALL.map(|k| look(k).0).into();
        assert_eq!(cells.len(), EnemyKind::ALL.len());
    }
}
