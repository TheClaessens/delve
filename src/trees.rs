// How a felled tree tips over and how it grows back. Only looks: `Game` decides what stands.
use super::*;
use crate::simulation::noise;
use bevy::animation::{AnimatedBy, AnimationTargetId, animated_field};
use bevy::curve::adaptors::LinearReparamCurve;
use std::f32::consts::FRAC_PI_2;

// The foot of the trunk, above the bottom of the art: two of its 32 rows.
const FOOT: f32 = 2. / 32.;

#[derive(Component)]
pub struct TreeSprite {
    index: usize,
    standing: bool,
}

// Shared by every tree. A tree only has a player while it falls or grows.
#[derive(Resource)]
struct Animations {
    graph: Handle<AnimationGraph>,
    target: AnimationTargetId,
    fall_left: AnimationNodeIndex,
    fall_right: AnimationNodeIndex,
    grow: AnimationNodeIndex,
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, load)
        .add_systems(Update, animate.after(play));
}

// The sprite pivots on its foot, so that it tips and grows from there.
pub fn bundle(index: usize, tree: &simulation::Tree, sprite: Sprite) -> impl Bundle {
    let standing = tree.cooldown == 0.;
    let foot = pos(tree.at) + Vec2::Y * (TREE_RISE - (1. - 2. * FOOT)) * TILE;
    (
        TreeSprite { index, standing },
        sprite,
        Anchor(Vec2::new(0., FOOT - 0.5)),
        Transform::from_translation(foot.extend(50. - tree.at.1)),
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
    let target = AnimationTargetId::from_name(&Name::new("tree"));
    let (graph, nodes) = AnimationGraph::from_clips(
        [fall(target, -1.), fall(target, 1.), grow(target)].map(|c| clips.add(c)),
    );
    commands.insert_resource(Animations {
        graph: graphs.add(graph),
        target,
        fall_left: nodes[0],
        fall_right: nodes[1],
        grow: nodes[2],
    });
}

// Away from the player. From straight above or below, neither side is further away.
fn falls_right(tree: Point, player: Point) -> bool {
    let aside = tree.0 - player.0;
    if aside.abs() < 0.25 {
        noise(tree.0 as i32, tree.1 as i32) & 1 == 0
    } else {
        aside > 0.
    }
}

fn animate(
    mut commands: Commands,
    session: Res<Session>,
    animations: Res<Animations>,
    mut trees: Query<(
        Entity,
        &mut TreeSprite,
        &mut Transform,
        &mut Visibility,
        Option<&AnimationPlayer>,
    )>,
) {
    for (entity, mut sprite, mut t, mut visible, player) in &mut trees {
        let tree = &session.0.trees[sprite.index];
        let standing = tree.cooldown == 0.;
        if sprite.standing != standing {
            sprite.standing = standing;
            (t.rotation, t.scale) = (Quat::IDENTITY, Vec3::ONE);
            *visible = Visibility::Visible;
            let mut player = AnimationPlayer::default();
            player.play(if standing {
                animations.grow
            } else if falls_right(tree.at, session.0.player) {
                animations.fall_right
            } else {
                animations.fall_left
            });
            commands.entity(entity).insert((
                player,
                AnimationGraphHandle(animations.graph.clone()),
                animations.target,
                AnimatedBy(entity),
            ));
        } else if player.is_some_and(AnimationPlayer::all_finished) {
            (t.rotation, t.scale) = (Quat::IDENTITY, Vec3::ONE);
            if !standing {
                *visible = Visibility::Hidden;
            }
            commands.entity(entity).remove::<(
                AnimationPlayer,
                AnimationGraphHandle,
                AnimationTargetId,
                AnimatedBy,
            )>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const STEP: f32 = 0.05;

    fn app() -> (App, Entity) {
        let mut game = simulation::test_game();
        game.trees.clear();
        game.plant(3, 0);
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
            .spawn(bundle(0, &game.trees[0], Sprite::default()))
            .id();
        app.insert_resource(Session(game, None));
        app.update();
        (app, tree)
    }

    // The size and lean of the tree after each step, while it is drawn.
    fn watch(app: &mut App, tree: Entity, cooldown: f32) -> Vec<(f32, f32)> {
        app.world_mut().resource_mut::<Session>().0.trees[0].cooldown = cooldown;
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
        let (mut app, tree) = app();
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
    fn a_tree_falls_away_from_either_side() {
        let tree = Point(3., 0.);
        assert!(falls_right(tree, Point(2., 0.)));
        assert!(!falls_right(tree, Point(4., 1.)));
    }
}
