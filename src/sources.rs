// How sources look: how they shake when hit, break and come back. A machine that is hit
// jolts like a rock. Only looks: `Game` decides what stands.
use super::*;
use crate::catalog::SourceKind;
use crate::factory::Machine;
use crate::simulation::{Source, noise};
use bevy::animation::{AnimatedBy, AnimationTargetId, animated_field};
use bevy::curve::adaptors::LinearReparamCurve;
use std::f32::consts::FRAC_PI_2;

// The foot of every source, above the bottom of its art: two rows of 16 for each tile.
const FOOT: f32 = 2. / 16.;

#[derive(Component)]
pub struct SourceSprite {
    index: usize,
    standing: bool,
    hits: u32,
}

// On the sprite of a machine, with the hits that it has shown.
#[derive(Component)]
pub struct Jolts {
    machine: u32,
    hits: u32,
}

impl Jolts {
    pub fn new(machine: &Machine) -> Self {
        Self {
            machine: machine.id,
            hits: machine.hits,
        }
    }
}

// Its art moves in the wind. See src/wind.rs.
#[derive(Component)]
pub struct Sways;

pub struct Look {
    // The sheet, and the column and row of the top of the art.
    art: (&'static str, u32, u32),
    // The colors of what flies off.
    pub splinters: [u32; 3],
    // The two colors of its crown, if it has one.
    pub leaves: Option<[u32; 2]>,
}

pub fn look(kind: SourceKind, index: usize, at: Point) -> Look {
    const STONE: [u32; 3] = [0xc0cbdc, 0x8b9bb4, 0x5a6988];
    match kind {
        SourceKind::Tree => {
            // The eastern woods have turned, and a few trees elsewhere.
            let gold = at.0 + at.1 > 10. || index % 7 == 2;
            Look {
                art: ("town.png", if gold { 3 } else { 4 }, 0),
                splinters: [0xeaa56c, 0xbd6c4a, 0x763b36],
                leaves: Some(if gold {
                    [0xfdbe53, 0xe38628]
                } else {
                    [0x84c669, 0x479f4a]
                }),
            }
        }
        SourceKind::Rock => Look {
            art: ("delve.png", 0, 0),
            splinters: STONE,
            leaves: None,
        },
        SourceKind::BronzeRock => Look {
            art: ("delve.png", 1, 0),
            splinters: [0xffd896, 0xe38628, STONE[1]],
            leaves: None,
        },
        SourceKind::Mushroom => Look {
            art: ("town.png", 5, 2),
            // Crumbs of the soil it leaves.
            splinters: [0xbd6c4a, 0x763b36, 0x5a6988],
            leaves: None,
        },
        SourceKind::Branch => Look {
            art: ("delve.png", 10, 0),
            splinters: [0xeaa56c, 0xbd6c4a, 0x763b36],
            leaves: None,
        },
        SourceKind::Pebble => Look {
            art: ("delve.png", 11, 0),
            splinters: STONE,
            leaves: None,
        },
    }
}

// To the left and to the right.
#[derive(Clone, Copy)]
struct Sides([AnimationNodeIndex; 2]);

// Shared by every source. One only has a player while it shakes, breaks or grows.
#[derive(Resource)]
struct Animations {
    graph: Handle<AnimationGraph>,
    target: AnimationTargetId,
    shake: Sides,
    fall: Sides,
    jolt: Sides,
    crumble: AnimationNodeIndex,
    pluck: AnimationNodeIndex,
    grow: AnimationNodeIndex,
}

impl Animations {
    fn hit(&self, kind: SourceKind) -> Sides {
        match kind {
            SourceKind::Tree => self.shake,
            // A find goes with its first hit, so it never shows one.
            SourceKind::Rock
            | SourceKind::BronzeRock
            | SourceKind::Mushroom
            | SourceKind::Branch
            | SourceKind::Pebble => self.jolt,
        }
    }

    fn broken(&self, kind: SourceKind) -> Sides {
        match kind {
            SourceKind::Tree => self.fall,
            SourceKind::Rock | SourceKind::BronzeRock => Sides([self.crumble; 2]),
            SourceKind::Mushroom | SourceKind::Branch | SourceKind::Pebble => {
                Sides([self.pluck; 2])
            }
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, load)
        .add_systems(Update, (animate.after(play), jolt.after(placement::redraw)));
}

pub fn spawn(commands: &mut Commands, index: usize, source: &Source, assets: &AssetServer) {
    let look = look(source.kind, index, source.at);
    let (sheet, x, y) = look.art;
    let tall = source.kind.spec().tall as u32;
    let sprite = tile(&assets.load(sheet), x, y, tall, TILE);
    let mut entity = commands.spawn(bundle(index, source, sprite));
    if look.leaves.is_some() {
        entity.insert(Sways);
    }
}

// The sprite pivots on its foot, so that it tips and grows from there.
fn bundle(index: usize, source: &Source, sprite: Sprite) -> impl Bundle {
    let spec = source.kind.spec();
    let standing = source.stands();
    let foot = pos(source.at) + Vec2::Y * (spec.rise - spec.tall / 2. + FOOT) * TILE;
    (
        SourceSprite {
            index,
            standing,
            hits: source.hits,
        },
        sprite,
        Anchor(Vec2::new(0., FOOT / spec.tall - 0.5)),
        Transform::from_translation(foot.extend(50. - source.at.1)),
        if standing {
            Visibility::Visible
        } else {
            Visibility::Hidden
        },
    )
}

type Stretch<T> = LinearReparamCurve<T, EasingCurve<T>>;

// One stretch of a curve, from one value to the next.
fn ease<T: Ease + Clone>(from: T, to: T, seconds: f32, function: EaseFunction) -> Stretch<T> {
    EasingCurve::new(from, to, function)
        .reparametrize_linear(interval(0., seconds).expect("a stretch takes time"))
        .expect("easing curves are bounded")
}

// Jolts this many degrees away from the hit, swings back past upright and settles.
fn shake(target: AnimationTargetId, side: f32, most: f32) -> AnimationClip {
    use EaseFunction::*;
    let lean = |part: f32| Quat::from_rotation_z(-side * (most * part).to_radians());
    let jolt = ease(lean(0.), lean(1.), 0.04, QuadraticOut)
        .chain(ease(lean(1.), lean(-0.57), 0.08, QuadraticInOut))
        .and_then(|c| c.chain(ease(lean(-0.57), lean(0.29), 0.07, QuadraticInOut)))
        .and_then(|c| c.chain(ease(lean(0.29), lean(0.), 0.06, QuadraticInOut)))
        .expect("the stretches are bounded");
    let mut clip = AnimationClip::default();
    clip.add_curve_to_target(
        target,
        AnimatableCurve::new(animated_field!(Transform::rotation), jolt),
    );
    clip
}

// Speeds up to the ground, bounces once, then shrinks into its foot.
fn fall(target: AnimationTargetId, side: f32) -> AnimationClip {
    use EaseFunction::*;
    let up = Quat::IDENTITY;
    let flat = Quat::from_rotation_z(-side * FRAC_PI_2);
    let bounced = Quat::from_rotation_z(-side * FRAC_PI_2 * 0.86);
    let tip = ease(up, flat, 0.36, CubicIn)
        .chain(ease(flat, bounced, 0.07, QuadraticOut))
        .and_then(|c| c.chain(ease(bounced, flat, 0.07, QuadraticIn)))
        .expect("the stretches are bounded");
    let shrink = ease(Vec3::ONE, Vec3::ONE, 0.46, Linear)
        .chain(ease(Vec3::ONE, Vec3::ZERO, 0.14, QuadraticIn))
        .expect("the stretches are bounded");
    let mut clip = AnimationClip::default();
    clip.add_curve_to_target(
        target,
        AnimatableCurve::new(animated_field!(Transform::rotation), tip),
    );
    clip.add_curve_to_target(
        target,
        AnimatableCurve::new(animated_field!(Transform::scale), shrink),
    );
    clip
}

// Bursts outward, then sinks flat into the ground.
fn crumble(target: AnimationTargetId) -> AnimationClip {
    use EaseFunction::*;
    let wide = Vec3::new(1.15, 0.8, 1.);
    let size = ease(Vec3::ONE, wide, 0.06, QuadraticOut)
        .chain(ease(wide, Vec3::new(0.7, 0., 1.), 0.14, QuadraticIn))
        .expect("the stretches are bounded");
    let mut clip = AnimationClip::default();
    clip.add_curve_to_target(
        target,
        AnimatableCurve::new(animated_field!(Transform::scale), size),
    );
    clip
}

// Stretches up out of the ground and is gone.
fn pluck(target: AnimationTargetId) -> AnimationClip {
    use EaseFunction::*;
    let squat = Vec3::new(1.2, 0.8, 1.);
    let long = Vec3::new(0.7, 1.5, 1.);
    let size = ease(Vec3::ONE, squat, 0.04, QuadraticOut)
        .chain(ease(squat, long, 0.07, QuadraticOut))
        .and_then(|c| c.chain(ease(long, Vec3::ZERO, 0.07, QuadraticIn)))
        .expect("the stretches are bounded");
    let mut clip = AnimationClip::default();
    clip.add_curve_to_target(
        target,
        AnimatableCurve::new(animated_field!(Transform::scale), size),
    );
    clip
}

fn grow(target: AnimationTargetId) -> AnimationClip {
    let mut clip = AnimationClip::default();
    let size = ease(Vec3::ZERO, Vec3::ONE, 0.5, EaseFunction::BackOut);
    clip.add_curve_to_target(
        target,
        AnimatableCurve::new(animated_field!(Transform::scale), size),
    );
    clip
}

fn load(
    mut commands: Commands,
    mut clips: ResMut<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let target = AnimationTargetId::from_name(&Name::new("source"));
    let (graph, nodes) = AnimationGraph::from_clips(
        [
            shake(target, -1., 7.),
            shake(target, 1., 7.),
            fall(target, -1.),
            fall(target, 1.),
            // A rock is heavy.
            shake(target, -1., 3.),
            shake(target, 1., 3.),
            crumble(target),
            pluck(target),
            grow(target),
        ]
        .map(|c| clips.add(c)),
    );
    commands.insert_resource(Animations {
        graph: graphs.add(graph),
        target,
        shake: Sides([nodes[0], nodes[1]]),
        fall: Sides([nodes[2], nodes[3]]),
        jolt: Sides([nodes[4], nodes[5]]),
        crumble: nodes[6],
        pluck: nodes[7],
        grow: nodes[8],
    });
}

// Away from the player. From straight above or below, neither side is further away.
fn falls_right(source: Point, player: Point) -> bool {
    let aside = source.0 - player.0;
    if aside.abs() < 0.25 {
        noise(source.0 as i32, source.1 as i32) & 1 == 0
    } else {
        aside > 0.
    }
}

fn animate(
    mut commands: Commands,
    session: Res<Session>,
    animations: Res<Animations>,
    mut sprites: Query<(
        Entity,
        &mut SourceSprite,
        &mut Transform,
        &mut Visibility,
        Option<&AnimationPlayer>,
    )>,
) {
    for (entity, mut sprite, mut t, mut visible, player) in &mut sprites {
        let source = &session.0.sources[sprite.index];
        let standing = source.stands();
        let hit = standing && source.hits > sprite.hits;
        sprite.hits = source.hits;
        if sprite.standing != standing || hit {
            sprite.standing = standing;
            (t.rotation, t.scale) = (Quat::IDENTITY, Vec3::ONE);
            *visible = Visibility::Visible;
            let mut player = AnimationPlayer::default();
            let side = usize::from(falls_right(source.at, session.0.player));
            player.play(if hit {
                animations.hit(source.kind).0[side]
            } else if standing {
                animations.grow
            } else {
                animations.broken(source.kind).0[side]
            });
            start(&mut commands, entity, &animations, player);
        } else if player.is_some_and(AnimationPlayer::all_finished) {
            (t.rotation, t.scale) = (Quat::IDENTITY, Vec3::ONE);
            if !standing {
                *visible = Visibility::Hidden;
            }
            stop(&mut commands, entity);
        }
    }
}

fn start(
    commands: &mut Commands,
    entity: Entity,
    animations: &Animations,
    player: AnimationPlayer,
) {
    commands.entity(entity).insert((
        player,
        AnimationGraphHandle(animations.graph.clone()),
        animations.target,
        AnimatedBy(entity),
    ));
}

fn stop(commands: &mut Commands, entity: Entity) {
    commands.entity(entity).remove::<(
        AnimationPlayer,
        AnimationGraphHandle,
        AnimationTargetId,
        AnimatedBy,
    )>();
}

fn jolt(
    mut commands: Commands,
    session: Res<Session>,
    animations: Res<Animations>,
    mut machines: Query<(Entity, &mut Jolts, &mut Transform, Option<&AnimationPlayer>)>,
) {
    for (entity, mut shown, mut t, player) in &mut machines {
        let Some(machine) = session.0.factory.get(shown.machine) else {
            continue;
        };
        let hit = machine.hits > shown.hits;
        shown.hits = machine.hits;
        if hit {
            t.rotation = Quat::IDENTITY;
            let mut player = AnimationPlayer::default();
            let side = usize::from(falls_right(machine.at, session.0.player));
            player.play(animations.jolt.0[side]);
            start(&mut commands, entity, &animations, player);
        } else if player.is_some_and(AnimationPlayer::all_finished) {
            t.rotation = Quat::IDENTITY;
            stop(&mut commands, entity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const STEP: f32 = 0.05;

    fn app(kind: SourceKind) -> (App, Entity) {
        let mut game = simulation::test_game();
        game.sources.clear();
        game.put(kind, 3, 0);
        game.player = Point(2., 0.);
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            bevy::animation::AnimationPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            STEP,
        )))
        .add_plugins(plugin);
        let tree = app
            .world_mut()
            .spawn(bundle(0, &game.sources[0], Sprite::default()))
            .id();
        app.insert_resource(Session(game, None));
        app.update();
        (app, tree)
    }

    // The size and lean of the tree after each step, while it is drawn.
    fn watch(app: &mut App, tree: Entity, cooldown: f32) -> Vec<(f32, f32)> {
        app.world_mut().resource_mut::<Session>().0.sources[0].cooldown = cooldown;
        (0..20)
            .filter_map(|_| {
                app.update();
                let t = app.world().get::<Transform>(tree).unwrap();
                let seen = app.world().get::<Visibility>(tree) == Some(&Visibility::Visible);
                seen.then(|| (t.scale.y, t.rotation.to_euler(EulerRot::ZYX).0))
            })
            .collect()
    }

    #[test]
    fn a_felled_tree_tips_away_from_the_player_and_grows_back_with_an_overshoot() {
        let (mut app, tree) = app(SourceKind::Tree);
        let resting = *app.world().get::<Transform>(tree).unwrap();

        let fall = watch(&mut app, tree, 40.);
        // About 0.6 s, tipping to the far side and never back past upright.
        assert!((10..=13).contains(&fall.len()), "{}", fall.len());
        assert!(fall.iter().all(|&(_, lean)| lean <= 0.));
        assert!(fall.iter().any(|&(_, lean)| lean < -1.5));
        assert!(app.world().get::<AnimationPlayer>(tree).is_none());

        let grow = watch(&mut app, tree, 0.);
        assert!(grow[0].0 < 0.7, "{}", grow[0].0);
        assert!(grow.iter().any(|&(size, _)| size > 1.05));
        assert_eq!(*app.world().get::<Transform>(tree).unwrap(), resting);
        assert!(app.world().get::<AnimationPlayer>(tree).is_none());
    }

    #[test]
    fn a_hit_shakes_the_tree_and_leaves_it_standing() {
        let (mut app, tree) = app(SourceKind::Tree);
        let resting = *app.world().get::<Transform>(tree).unwrap();
        for hits in 1..SourceKind::Tree.spec().hits {
            app.world_mut().resource_mut::<Session>().0.sources[0].hits = hits;
            let shake = watch(&mut app, tree, 0.);
            assert_eq!(shake.len(), 20);
            // Away from the player first, then back past upright.
            assert!(shake[..3].iter().any(|&(_, lean)| lean < -0.02));
            assert!(shake.iter().any(|&(_, lean)| lean > 0.02));
            assert!(shake.iter().all(|&(size, _)| size == 1.));
            assert_eq!(*app.world().get::<Transform>(tree).unwrap(), resting);
            assert!(app.world().get::<AnimationPlayer>(tree).is_none());
        }
    }

    #[test]
    fn a_rock_only_jolts_and_crumbles_where_it_stands() {
        let (mut app, rock) = app(SourceKind::Rock);
        let resting = *app.world().get::<Transform>(rock).unwrap();
        app.world_mut().resource_mut::<Session>().0.sources[0].hits = 1;
        let jolt = watch(&mut app, rock, 0.);
        let most = jolt.iter().map(|t| t.1.abs()).fold(0., f32::max);
        assert!(most > 0.01 && most < 0.06, "{most}");
        let crumble = watch(&mut app, rock, 90.);
        assert!((2..=5).contains(&crumble.len()), "{}", crumble.len());
        assert!(crumble.iter().all(|t| t.1 == 0.));
        watch(&mut app, rock, 0.);
        assert_eq!(*app.world().get::<Transform>(rock).unwrap(), resting);
    }

    #[test]
    fn a_harvested_mushroom_stretches_upwards_and_is_gone() {
        let (mut app, mushroom) = app(SourceKind::Mushroom);
        let resting = *app.world().get::<Transform>(mushroom).unwrap();
        let regrow = SourceKind::Mushroom.spec().regrow;
        let pull = watch(&mut app, mushroom, regrow);
        assert!((2..=5).contains(&pull.len()), "{}", pull.len());
        assert!(pull.iter().any(|t| t.0 > 1.2));
        assert!(pull.iter().all(|t| t.1 == 0.));
        watch(&mut app, mushroom, 0.);
        assert_eq!(*app.world().get::<Transform>(mushroom).unwrap(), resting);
    }

    #[test]
    fn a_hit_machine_jolts_and_settles() {
        let (mut app, _) = app(SourceKind::Rock);
        let machine = &app.world().resource::<Session>().0.factory.machines[0];
        let (id, jolts) = (machine.id, Jolts::new(machine));
        let resting = Transform::from_xyz(1., 2., 3.);
        let body = app.world_mut().spawn((jolts, resting)).id();
        app.update();
        assert!(app.world().get::<AnimationPlayer>(body).is_none());
        let mut session = app.world_mut().resource_mut::<Session>();
        session.0.factory.get_mut(id).unwrap().hits = 1;
        let mut most: f32 = 0.;
        for _ in 0..20 {
            app.update();
            let t = app.world().get::<Transform>(body).unwrap();
            most = most.max(t.rotation.to_euler(EulerRot::ZYX).0.abs());
        }
        assert!(most > 0.01 && most < 0.06, "{most}");
        assert_eq!(*app.world().get::<Transform>(body).unwrap(), resting);
        assert!(app.world().get::<AnimationPlayer>(body).is_none());
    }

    #[test]
    fn a_tree_falls_away_from_either_side() {
        let tree = Point(3., 0.);
        assert!(falls_right(tree, Point(2., 0.)));
        assert!(!falls_right(tree, Point(4., 1.)));
    }
}
