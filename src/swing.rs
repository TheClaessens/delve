// How a swing of a tool moves, the air it cuts and what flies off what it hits.
use super::*;
use crate::simulation::noise;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::sprite_render::{AlphaMode2d, Material2d, Material2dPlugin};
use std::f32::consts::FRAC_PI_2;

pub const SHADER: &str = "shaders/swoosh.wesl";
// The square that holds the trail. The shader has the same, in art pixels.
const SIZE: f32 = 48. * TILE / 16.;
// What the tool turns around, relative to the worker.
const CHEST: Vec2 = Vec2::new(0., -8.);
const IMPACT_AT: f32 = IMPACT / SWING;
// When the tool stops going back and comes down.
const STRIKE: f32 = IMPACT_AT * 0.6;
// When the tool has come to a stop.
const STOP: f32 = IMPACT_AT + 0.2;
// While the trail closes behind the blade. Until then all of it shows, or it would be gone in
// a few frames.
const CLOSING: (f32, f32) = (0.65, 1.);
// How far the worker leans into a hit.
const LUNGE: f32 = 5.;
const GRAVITY: f32 = 700.;

#[derive(AsBindGroup, Asset, TypePath, Clone, Default)]
struct Air {
    #[uniform(0)]
    arc: Vec4,
}

impl Material2d for Air {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

#[derive(Component)]
struct Swoosh;

// A splinter, a pebble or a leaf. Its path follows from its age alone.
#[derive(Component, Clone, Copy)]
struct Chip {
    from: Vec2,
    speed: Vec2,
    gravity: f32,
    // The height at which it lies down.
    ground: f32,
    age: f32,
    life: f32,
}

pub fn plugin(app: &mut App) {
    app.add_plugins(Material2dPlugin::<Air>::default())
        .add_observer(equip)
        .add_systems(
            Update,
            (cut.after(draw), (splinter, fly).chain().after(announce)),
        );
}

// The trail hangs on the worker, so it moves along.
fn equip(
    added: On<Add<Worker>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Air>>,
) {
    commands.spawn((
        Swoosh,
        ChildOf(added.entity),
        Mesh2d(meshes.add(Rectangle::from_length(SIZE))),
        MeshMaterial2d(materials.add(Air::default())),
        // Between the worker and the axe.
        Transform::from_translation(CHEST.extend(0.03)),
        Visibility::Hidden,
    ));
}

// Rotation and hand position of the held tool, relative to the worker. `progress` runs from 0 to
// 1 over a swing and `aim` points from the player to the swing's target. The tool sticks in what
// it hits. Otherwise it swings through.
pub fn tool_pose(progress: f32, aim: Vec2, left: bool, hits: bool) -> (f32, Vec2) {
    // Solved for the unmirrored art, which faces left, then mirrored.
    let side = if left { -1. } else { 1. };
    let elevation = aim.y.atan2(aim.x * side);
    let reach = Vec2::new(-elevation.cos(), elevation.sin());
    // Turns the upright handle onto the aim.
    let hit = FRAC_PI_2 - elevation;
    let rest = (0.17, Vec2::new(-22., -15.));
    let follow = if hits {
        (hit + 0.1, CHEST + reach * 14.)
    } else {
        (hit + 1.2, CHEST + reach * 8.)
    };
    let keys = [
        (0., rest),
        (STRIKE, (hit - 2.3, CHEST - reach * 10.)),
        (IMPACT_AT, (hit, CHEST + reach * 16.)),
        (STOP, follow),
        (1., rest),
    ];
    let p = progress.clamp(0., 1.);
    let i = keys[1..].iter().position(|k| p <= k.0).unwrap();
    let ((start, from), (end, to)) = (keys[i], keys[i + 1]);
    let mut t = (p - start) / (end - start);
    // The chop speeds up into the hit, and what follows slows down.
    if i == 1 {
        t *= t;
    } else if i == 2 {
        t *= 2. - t;
    }
    let angle = from.0 + (to.0 - from.0) * t;
    let offset = from.1.lerp(to.1, t);
    (-side * angle, Vec2::new(-side * offset.x, offset.y))
}

// How far the worker leans toward the aim: back a little, then into the hit.
pub fn lunge(progress: f32, aim: Vec2) -> Vec2 {
    let lean = if progress < STRIKE {
        -0.5 * progress / STRIKE
    } else if progress < IMPACT_AT {
        -0.5 + 1.5 * (progress - STRIKE) / (IMPACT_AT - STRIKE)
    } else {
        (1. - progress) / (1. - IMPACT_AT)
    };
    aim.normalize_or_zero() * lean * LUNGE
}

// The outermost point of the blade from the hand, for a worker that faces right. The trail
// follows it. Nothing else is ever swung.
fn blade_point(item: Item) -> Vec2 {
    match item {
        // The outer corner. The pickaxe swings as if it had the shape of the axe.
        Item::Axe | Item::Pickaxe => Vec2::new(16., 32.),
        // The tip, straight above the grip.
        Item::BronzeSword | Item::RustySword | Item::BoneClub => Vec2::new(0., 36.),
        Item::Feeder
        | Item::Mill
        | Item::Stove
        | Item::Furnace
        | Item::Bench
        | Item::Anvil
        | Item::Wood
        | Item::Planks
        | Item::Stone
        | Item::BronzeOre
        | Item::BronzeBar
        | Item::Mushroom
        | Item::Stew
        | Item::Bone
        | Item::RawMeat
        | Item::Hide
        | Item::Gel
        | Item::Roast
        | Item::HideCap
        | Item::HideVest
        | Item::BoneHelm => Vec2::ZERO,
    }
}

// Where the edge of the blade is, from the worker's chest.
fn blade(item: Item, progress: f32, aim: Vec2, left: bool, hits: bool) -> Vec2 {
    let (angle, hand) = tool_pose(progress, aim, left, hits);
    let point = blade_point(item);
    let edge = if left {
        point * Vec2::new(-1., 1.)
    } else {
        point
    };
    hand + Vec2::from_angle(angle).rotate(edge) - CHEST
}

// The stretch the blade went through: the angle and distance of its tail, how far it
// turned since and its distance now. Nothing while the tool is not coming down.
fn arc(item: Item, progress: f32, aim: Vec2, left: bool, hits: bool) -> Option<Vec4> {
    const PARTS: usize = 12;
    let closed = (progress - CLOSING.0) / (CLOSING.1 - CLOSING.0);
    let tail = STRIKE + (STOP - STRIKE) * closed.clamp(0., 1.);
    let head = progress.min(STOP);
    if tail >= head {
        return None;
    }
    let at = |i: usize| {
        let part = i as f32 / PARTS as f32;
        blade(item, tail + (head - tail) * part, aim, left, hits)
    };
    // In small steps, because a turn of more than half a circle has no direction of its own.
    let turn: f32 = (0..PARTS).map(|i| at(i).angle_to(at(i + 1))).sum();
    let (from, to) = (at(0), at(PARTS));
    Some(Vec4::new(from.to_angle(), from.length(), turn, to.length()))
}

fn cut(
    session: Res<Session>,
    workers: Query<&Sprite, With<Worker>>,
    mut materials: ResMut<Assets<Air>>,
    mut trails: Query<(&MeshMaterial2d<Air>, &mut Visibility), With<Swoosh>>,
) {
    let g = &session.0;
    let left = workers.single().is_ok_and(|s| s.flip_x);
    let swing = g.swing.as_ref();
    let arc = swing.filter(|s| g.hotbar.held() == s.tool).and_then(|s| {
        let aim = pos(s.aim) - pos(s.from);
        // Bare hands leave no trail.
        arc(s.tool?, s.elapsed / SWING, aim, left, s.hits())
    });
    for (material, mut visible) in &mut trails {
        visible.set_if_neq(if arc.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(arc) = arc
            && let Some(mut air) = materials.get_mut(&material.0)
        {
            air.arc = arc;
        }
    }
}

// The metal and the wood of a machine.
const MACHINE_SPLINTERS: [u32; 3] = [0xc0cbdc, 0xbd6c4a, 0x5a6988];

// Splinters fly back at the player, or on from an enemy, and leaves fall from a crown. What breaks loses more.
fn splinter(
    mut commands: Commands,
    mut happened: MessageReader<Happened>,
    session: Res<Session>,
    time: Res<Time>,
) {
    for &Happened(event) in happened.read() {
        let sources = &session.0.sources;
        let source = |kind, at| {
            let index = sources.iter().position(|s| s.at == at)?;
            let look = sources::look(kind, index, at);
            Some((look.splinters, look.leaves))
        };
        let plain = |colors| Some((colors, None));
        let (colors, at, splinters, leaves) = match event {
            // What is harvested by hand is not chopped into, and loses a few crumbs.
            Event::Struck(kind, at) if kind.spec().tool.is_some() => (source(kind, at), at, 6, 3),
            Event::Broke(kind, at) => (source(kind, at), at, 4, 9),
            Event::Knocked(at) => (plain(MACHINE_SPLINTERS), at, 6, 3),
            Event::Dismantled(at) => (plain(MACHINE_SPLINTERS), at, 4, 9),
            Event::Hurt(kind, at) => (plain(enemy_sprites::splinters(kind)), at, 6, 0),
            Event::Slain(kind, at) => (plain(enemy_sprites::splinters(kind)), at, 10, 0),
            _ => continue,
        };
        let Some((colors, crown)) = colors else {
            continue;
        };
        // Without a crown, all of them are splinters.
        let (splinters, leaves) = match crown {
            Some(_) => (splinters, leaves),
            None => (splinters + leaves / 2, 0),
        };
        let foot = pos(at);
        // Off an enemy they fly the way it is pushed.
        let beaten = matches!(event, Event::Hurt(..) | Event::Slain(..));
        let away = if beaten { -1. } else { 1. };
        let back = (pos(session.0.player) - foot).normalize_or_zero() * away;
        // In front of it and of the worker beside it.
        let z = 50.6 - at.1.min(session.0.player.1);
        let now = time.elapsed().as_millis() as i32;
        for i in 0..splinters + leaves {
            // Three numbers from -1 to 1.
            let n = noise(now, i + 100 * splinters);
            let [a, b, c] = [0, 8, 16].map(|s| ((n >> s) & 255) as f32 / 127.5 - 1.);
            let leaf = crown.filter(|_| i >= splinters);
            let (chip, color, size) = if let Some(colors) = leaf {
                let chip = Chip {
                    from: foot + Vec2::new(a * 20., 45. + b * 18.),
                    speed: Vec2::new(c * 45., 20.),
                    gravity: 130.,
                    ground: foot.y - 10. + b * 8.,
                    age: 0.,
                    life: 0.85 + c * 0.15,
                };
                (chip, colors[i as usize % 2], 6.)
            } else {
                let from = foot + back * 8. + Vec2::Y * 2.;
                let chip = Chip {
                    from,
                    speed: back * 90. + Vec2::new(a * 90., 130. + b * 70.),
                    gravity: GRAVITY,
                    ground: foot.y - 14. + back.y * 12. + c * 8.,
                    age: 0.,
                    life: 0.5 + c * 0.1,
                };
                (
                    chip,
                    colors[i as usize % 3],
                    if i % 2 == 0 { 6. } else { 3. },
                )
            };
            commands.spawn((
                chip,
                block(size, size, color),
                Transform::from_translation(chip.from.extend(z)),
            ));
        }
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut chips: Query<(Entity, &mut Chip, &mut Transform)>,
) {
    for (entity, mut chip, mut t) in &mut chips {
        chip.age += time.delta_secs();
        if chip.age >= chip.life {
            commands.entity(entity).despawn();
            continue;
        }
        t.translation = path(&chip).extend(t.translation.z);
    }
}

fn path(chip: &Chip) -> Vec2 {
    let &Chip { from, speed, .. } = chip;
    let height = |age: f32| from.y + speed.y * age - chip.gravity * age * age / 2.;
    // It stays where it meets the ground.
    let fall = speed.y + (speed.y * speed.y + 2. * chip.gravity * (from.y - chip.ground)).sqrt();
    let age = chip.age.min(fall / chip.gravity);
    Vec2::new(from.x + speed.x * age, height(age)).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AIMS: [Vec2; 4] = [Vec2::X, Vec2::Y, Vec2::NEG_Y, Vec2::new(3., 2.)];

    #[test]
    fn the_axe_swings_onto_its_aim_mirrors_and_returns_to_rest() {
        for (aim, hits) in AIMS.into_iter().flat_map(|a| [(a, true), (a, false)]) {
            let mirrored = Vec2::new(-aim.x, aim.y);
            let (angle, _) = tool_pose(IMPACT_AT, aim, false, hits);
            let handle = Vec2::from_angle(angle).rotate(Vec2::Y);
            assert!((handle - aim.normalize()).length() < 0.001, "{aim}");
            for progress in [0., 0.2, IMPACT_AT, 0.6, 1.] {
                let (a, p) = tool_pose(progress, aim, false, hits);
                let (b, q) = tool_pose(progress, mirrored, true, hits);
                assert!((a + b).abs() < 0.001 && (p - q * Vec2::new(-1., 1.)).length() < 0.001);
            }
            let (angle, offset) = tool_pose(0., aim, false, hits);
            let end = tool_pose(1., aim, false, hits);
            assert!((end.0 - angle).abs() < 0.001 && (end.1 - offset).length() < 0.001);
        }
    }

    #[test]
    fn the_trail_follows_the_blade_and_closes_before_the_swing_ends() {
        let swung = Item::ALL.into_iter().filter(|i| i.swings());
        for (item, aim) in swung.flat_map(|i| AIMS.map(|a| (i, a))) {
            assert_eq!(arc(item, 0., aim, false, true), None);
            assert_eq!(arc(item, STRIKE, aim, false, true), None);
            assert_eq!(arc(item, 1., aim, false, false), None);
            let hit = arc(item, IMPACT_AT, aim, false, true).unwrap();
            // Clockwise for a worker that faces right, and it ends at the blade.
            assert!((-3.5..-1.5).contains(&hit.z), "{item:?} {aim}: {hit}");
            let end = Vec2::from_angle(hit.x + hit.z) * hit.w;
            let tip = blade(item, IMPACT_AT, aim, false, true);
            assert!((end - tip).length() < 0.01);
            assert!(end.length() < SIZE / 2., "{item:?} {aim}: {end}");
            // A miss swings through.
            let through = |hits| arc(item, 0.7, aim, false, hits).unwrap().z;
            assert!(through(false) < through(true) - 0.5, "{item:?} {aim}");
        }
    }

    // Every swung item has a blade, and nothing else does.
    #[test]
    fn each_item_that_swings_has_a_blade() {
        for item in Item::ALL {
            assert_eq!(blade_point(item) != Vec2::ZERO, item.swings(), "{item:?}");
        }
    }

    #[test]
    fn splinters_land_and_stay_down() {
        let mut chip = Chip {
            from: Vec2::ZERO,
            speed: Vec2::new(50., 100.),
            gravity: GRAVITY,
            ground: -20.,
            age: 0.1,
            life: 1.,
        };
        assert!(path(&chip).y > 0.);
        chip.age = 0.6;
        let landed = path(&chip);
        assert_eq!(landed.y, -20.);
        chip.age = 0.9;
        assert_eq!(path(&chip), landed);
    }
}
