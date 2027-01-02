// How enemies look: each is one picture that hops, trots or walks. `Game` decides where they are
// and what they do. The motion follows from the clock and from that, so a pause freezes it.
use super::*;
use catalog::EnemyKind;
use enemies::{Enemy, Facing, Mind, STRIKE};
use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// How fast an enemy gets into its stride and comes to rest again, each second.
const SETTLE: f32 = 7.;

// Seconds that a hit enemy is white, and that a slain one takes to shrink away.
const FLASH: f32 = 0.12;
const FADE: f32 = 0.3;
// How fast it flies then, in pixels each second.
const THROWN: f32 = 150.;
// Seconds that a new one takes to grow to its size, for a view so wide that it shows that.
const ARRIVE: f32 = 0.3;
// Bright enough to turn all of the art but its outline white.
const WHITE_HOT: Color = Color::linear_rgb(9., 9., 9.);

// What one that is about to attack turns to.
const GLOW: LinearRgba = LinearRgba::rgb(4., 1.3, 0.7);
// Seconds after an attack in which it stands up again.
const RETURN: f32 = 0.3;

// The id of an enemy.
#[derive(Component)]
pub struct EnemySprite(pub u32);

// A slain enemy is gone from the game. Its sprite flies on and shrinks away.
#[derive(Component)]
struct Fading {
    age: f32,
    speed: Vec2,
}

// What it holds, as a child of its sprite.
#[derive(Component, Clone, Copy)]
enum Weapon {
    Spear,
    Sword,
}

// What the sprite remembers of the frames before.
#[derive(Component, Default)]
struct Motion {
    // From 0 at rest to 1 in full stride. Without it, one that stops in mid-air would snap down.
    stride: f32,
    // From 0 when it appears to 1 at its full size.
    size: f32,
    // The damage that has been shown, and the seconds left of the flash for the last hit.
    hurt: f32,
    flash: f32,
    // Toward the player at its last attack, with a length of one.
    aim: Vec2,
}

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

// What it attacks with, and its cell. The others use their body.
fn weapon(kind: EnemyKind) -> Option<(Weapon, u32)> {
    match kind {
        EnemyKind::Goblin => Some((Weapon::Spear, 17)),
        EnemyKind::Skeleton => Some((Weapon::Sword, 24)),
        EnemyKind::Slime | EnemyKind::Boar | EnemyKind::Wolf => None,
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
    // Those that are there when the game is first drawn have been there.
    let size = if drawn.is_empty() { 1. } else { 0. };
    let enemies = session.0.enemies.list.iter();
    for enemy in enemies.filter(|e| !drawn.contains(&e.id)) {
        let mut sprite = commands.spawn((
            EnemySprite(enemy.id),
            Motion {
                hurt: enemy.hurt,
                size,
                ..default()
            },
            tile(&assets.load("delve.png"), look(enemy.kind).0, 0, 1, TILE),
            // It stands on the bottom row, and squashes toward it.
            Anchor::BOTTOM_CENTER,
            Transform::default(),
        ));
        if let Some((weapon, cell)) = weapon(enemy.kind) {
            sprite.with_child((
                weapon,
                tile(&assets.load("delve.png"), cell, 0, 1, TILE),
                // The grip, just above the bottom of the tile.
                Anchor(Vec2::new(0., -6. / 16.)),
                Transform::default(),
            ));
        }
    }
}

type Drawn = (
    Entity,
    &'static EnemySprite,
    &'static mut Motion,
    &'static mut Sprite,
    &'static mut Transform,
    Option<&'static Children>,
);

fn show(
    mut commands: Commands,
    session: Res<Session>,
    time: Res<Time>,
    zoom: Res<zoom::Zoom>,
    mut sprites: Query<Drawn>,
    mut weapons: Query<(&Weapon, &mut Sprite, &mut Transform), Without<EnemySprite>>,
) {
    for (entity, shown, mut motion, mut sprite, mut t, held) in &mut sprites {
        let held = held.into_iter().flatten().copied();
        let mut enemies = session.0.enemies.list.iter();
        let Some(enemy) = enemies.find(|e| e.id == shown.0) else {
            let mut entity = commands.entity(entity);
            let away = t.translation.xy() - pos(session.0.player);
            entity.remove::<EnemySprite>().insert(Fading {
                age: 0.,
                speed: away.normalize_or_zero() * THROWN,
            });
            sprite.color = WHITE_HOT;
            for child in held {
                if let Ok((_, mut sprite, _)) = weapons.get_mut(child) {
                    sprite.color = WHITE_HOT;
                }
            }
            continue;
        };
        if enemy.hurt > motion.hurt {
            motion.flash = FLASH;
        } else {
            motion.flash -= time.delta_secs();
        }
        motion.hurt = enemy.hurt;
        let toward = match enemy.mind {
            Mind::WindUp { .. } => Some(session.0.player),
            Mind::Strike { to, .. } => Some(to),
            _ => None,
        };
        if let Some(to) = toward {
            motion.aim = (pos(to) - pos(enemy.at)).normalize_or_zero();
        }
        let throw = Throw::of(enemy);
        sprite.color = if motion.flash > 0. {
            WHITE_HOT
        } else if matches!(enemy.mind, Mind::WindUp { .. }) {
            let glow = LinearRgba::WHITE.mix(&GLOW, throw.back);
            glow.into()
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
        motion.stride = motion.stride.move_towards(goal, SETTLE * time.delta_secs());
        motion.size = (motion.size + time.delta_secs() / ARRIVE).min(1.);
        // Each moves in its own time.
        let (lift, scale) = pose(
            look(enemy.kind).1,
            motion.stride,
            time.elapsed_secs(),
            enemy.id as f32 * 1.7,
        );
        let left = enemy.facing == Facing::Left;
        let side = if left { -1. } else { 1. };
        let armed = weapon(enemy.kind).is_some();
        let (lean, turn) = throw.body(motion.aim, side, armed);
        let foot = pos(enemy.at) + Vec2::Y * (lift - TILE / 2.) + lean;
        sprite.flip_x = left;
        t.rotation = Quat::from_rotation_z(turn);
        // Just under a worker on the same row.
        t.translation = zoom.snap(foot).extend(50.4 - enemy.at.1);
        // It crouches before it jumps.
        let crouch = Vec2::new(1. + throw.back * 0.1, 1. - throw.back * 0.14);
        t.scale = (scale * crouch * motion.size).extend(1.);
        for child in held {
            let Ok((weapon, mut art, mut t)) = weapons.get_mut(child) else {
                continue;
            };
            let (angle, hand) = throw.weapon(*weapon, motion.aim, side);
            art.color = sprite.color;
            art.flip_x = left;
            // The body leans, but the weapon points where it goes. It is just above the body.
            t.translation = Vec2::from_angle(-turn).rotate(hand).extend(0.05);
            t.rotation = Quat::from_rotation_z(angle - turn);
        }
    }
}

// How far an attack is drawn back and how far it is thrown out, each from 0 to 1 and together
// never more than 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Throw {
    back: f32,
    out: f32,
}

impl Throw {
    fn of(enemy: &Enemy) -> Self {
        let spec = enemy.kind.spec();
        let part = |time: f32, whole: f32| (1. - time / whole).clamp(0., 1.);
        match enemy.mind {
            Mind::WindUp { time } => {
                // Back within the first half, and then it holds still before it comes.
                let t = (part(time, spec.wind_up) * 2.).min(1.);
                Self {
                    back: t * (2. - t),
                    out: 0.,
                }
            }
            Mind::Strike { time, .. } => {
                let out = (part(time, STRIKE) * 3.).min(1.);
                Self {
                    back: 1. - out,
                    out,
                }
            }
            Mind::Rest { time } => Self {
                back: 0.,
                out: (1. - (spec.rest - time) / RETURN).clamp(0., 1.),
            },
            Mind::Idle { .. } | Mind::Roam { .. } | Mind::Hunt { .. } | Mind::Stunned { .. } => {
                Self::default()
            }
        }
    }

    // Where the body goes and how far it turns. `side` is 1 for one that faces right. A weapon
    // does most of the work for who has one.
    fn body(self, aim: Vec2, side: f32, armed: bool) -> (Vec2, f32) {
        let (lean, lunge) = if armed { (7., 9.) } else { (13., 26.) };
        let at = aim * (self.out * lunge - self.back * lean);
        (at, side * (self.back * 0.4 - self.out * 0.25))
    }

    // The angle of the weapon and where the hand is, from the foot.
    fn weapon(self, weapon: Weapon, aim: Vec2, side: f32) -> (f32, Vec2) {
        let chest = Vec2::new(0., 18.);
        // Turns the upright weapon onto the aim, over the side that the enemy faces.
        let mut onto = aim.to_angle() - FRAC_PI_2;
        if side > 0. && onto > FRAC_PI_2 {
            onto -= TAU;
        } else if side < 0. && onto < -FRAC_PI_2 {
            onto += TAU;
        }
        let rest = (-side * 0.15, Vec2::new(side * 21., 11.));
        let (back, out) = match weapon {
            Weapon::Spear => ((onto, chest - aim * 20.), (onto, chest + aim * 32.)),
            Weapon::Sword => (
                (onto + side * 2.3, chest - aim * 8. + Vec2::Y * 6.),
                (onto - side * 0.5, chest + aim * 18.),
            ),
        };
        let still = 1. - self.back - self.out;
        (
            rest.0 * still + back.0 * self.back + out.0 * self.out,
            rest.1 * still + back.1 * self.back + out.1 * self.out,
        )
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
    fn an_attack_goes_back_first_and_then_out_toward_the_aim() {
        let throw = |mind| {
            Throw::of(&Enemy {
                mind,
                ..Enemy::default()
            })
        };
        let spec = EnemyKind::Slime.spec();
        let to = Point::default();
        let ready = throw(Mind::WindUp { time: 0.01 });
        let hit = throw(Mind::Strike { to, time: 0.01 });
        assert_eq!((ready.back, ready.out), (1., 0.));
        assert_eq!((hit.back, hit.out), (0., 1.));
        // Each part goes on where the one before it ended.
        let start = throw(Mind::WindUp { time: spec.wind_up });
        assert_eq!(start, throw(Mind::default()));
        assert_eq!(throw(Mind::Strike { to, time: STRIKE }), ready);
        assert_eq!(throw(Mind::Rest { time: spec.rest }), hit);
        assert_eq!(throw(Mind::Rest { time: 0. }), start);
        let aims = [
            (Vec2::X, 1.),
            (Vec2::NEG_X, -1.),
            (Vec2::NEG_Y, 1.),
            (Vec2::NEG_Y, -1.),
        ];
        for (aim, side) in aims {
            for armed in [true, false] {
                let along = |b: Throw| b.body(aim, side, armed).0.dot(aim);
                assert!(along(ready) < -5. && along(hit) > 5.);
            }
            // The spear points at the aim all the way.
            for b in [ready, hit] {
                let (angle, _) = b.weapon(Weapon::Spear, aim, side);
                assert!((Vec2::from_angle(angle).rotate(Vec2::Y) - aim).length() < 0.001);
            }
            let tip = |b: Throw| {
                let (angle, hand) = b.weapon(Weapon::Sword, aim, side);
                (hand + Vec2::from_angle(angle).rotate(Vec2::Y) * 40.).dot(aim)
            };
            assert!(tip(hit) > tip(ready) + 30.);
        }
    }

    #[test]
    fn every_kind_has_a_picture_of_its_own() {
        let cells: HashSet<u32> = EnemyKind::ALL.map(|k| look(k).0).into();
        assert_eq!(cells.len(), EnemyKind::ALL.len());
    }
}
