// Wind in the trees, drawn by the graphics card. The shader reads the game clock, so a pause
// stops the trees as well.
use super::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use sources::Sways;

pub const SHADER: &str = "shaders/wind.wesl";
// Room beside the art for the rows that lean out of it, in art pixels. The shader has the same.
const MARGIN: f32 = 2.;

// One for all trees. The shader needs no settings, but only a bindless material lets gold and
// green trees be drawn together, and that takes some data.
#[derive(AsBindGroup, Asset, TypePath, Clone)]
#[data(50, Vec4, binding_array(101))]
#[bindless(index_table(range(50..51), binding(100)))]
struct Wind {}

impl From<&Wind> for Vec4 {
    fn from(_: &Wind) -> Self {
        Vec4::ZERO
    }
}

impl MaterialExtension2d for Wind {
    fn fragment_shader() -> Option<ShaderRef> {
        Some(SHADER.into())
    }
}

#[derive(Resource)]
struct Material(Handle<Wind>);

pub fn plugin(app: &mut App) {
    app.add_plugins(SpriteMaterialPlugin::<Wind>::default())
        .add_observer(sway);
    let wind = app.world_mut().resource_mut::<Assets<Wind>>().add(Wind {});
    app.insert_resource(Material(wind));
}

fn sway(
    added: On<Add<Sways>>,
    mut commands: Commands,
    material: Res<Material>,
    mut sprites: Query<&mut Sprite, With<Sways>>,
) {
    let Ok(mut sprite) = sprites.get_mut(added.entity) else {
        return;
    };
    if let Some(rect) = &mut sprite.rect {
        rect.min.x -= MARGIN;
        rect.max.x += MARGIN;
    }
    if let Some(size) = &mut sprite.custom_size {
        size.x += 2. * MARGIN * TILE / 16.;
    }
    commands
        .entity(added.entity)
        .insert(SpriteMaterial(material.0.clone()));
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::dev::stage::Stage;
    use catalog::SourceKind;
    use std::time::Duration;

    // The tree at 3,0 on the screen: the top left of its art, and the size of an art pixel.
    const LEFT: usize = 576 + 3 * 48 - 24;
    const TOP: usize = 360 - 71;
    const PIXEL: usize = 3;

    // Each art row of the tree, with room for two art pixels on both sides.
    fn rows(stage: &mut Stage) -> Vec<Vec<u8>> {
        let picture = stage.snapshot().expect("a picture");
        let width = picture.width() as usize;
        let data = picture.data.expect("a picture has pixels");
        (0..32)
            .map(|row| {
                let start = ((TOP + row * PIXEL + 1) * width + LEFT - 2 * PIXEL) * 4;
                data[start..start + 20 * PIXEL * 4].to_vec()
            })
            .collect()
    }

    // How many art pixels each row stands to the right of where it rests.
    fn shifts(rows: &[Vec<u8>], still: &[Vec<u8>]) -> Vec<usize> {
        let background = &still[0][..4];
        rows.iter()
            .zip(still)
            .map(|(row, still)| {
                (0..=2)
                    .find(|k| {
                        let gap = background.repeat(k * PIXEL);
                        *row == [&gap, &still[..still.len() - gap.len()]].concat()
                    })
                    .expect("a row only moves by whole art pixels, and stays whole")
            })
            .collect()
    }

    fn pass(stage: &mut Stage, seconds: f32) {
        stage.frame(Duration::from_secs_f32(seconds), vec![]);
    }

    #[test]
    fn the_crown_sways_by_whole_art_pixels_and_a_pause_stops_it() {
        let mut game = simulation::test_game();
        game.sources.clear();
        game.put(SourceKind::Tree, 3, 0);
        // The camera follows, so this puts the map's centre in the middle of the screen.
        game.player = Point(0., 0.);
        let mut stage = Stage::new(game, true).unwrap();
        // Only the tree, against the plain background.
        let world = stage.app().world_mut();
        type Scenery = Or<(With<Sprite>, With<bevy::sprite_render::TilemapChunk>)>;
        let mut others = world.query_filtered::<Entity, (Scenery, Without<Sways>)>();
        for entity in others.iter(world).collect::<Vec<_>>() {
            if let Ok(entity) = world.get_entity_mut(entity) {
                entity.despawn();
            }
        }
        let mut trees = world.query_filtered::<Entity, With<Sways>>();
        let tree = trees.single(world).unwrap();
        let scale = |stage: &mut Stage, scale: f32| {
            let mut tree = stage.app().world_mut().entity_mut(tree);
            tree.get_mut::<Transform>().unwrap().scale = Vec3::splat(scale);
        };

        // A scaled tree holds still, and this is too little to see.
        scale(&mut stage, 1.000001);
        stage.still();
        let still = rows(&mut stage);
        assert!(
            still.iter().any(|row| *row != still[31]),
            "the tree is in view"
        );
        scale(&mut stage, 1.);

        let mut tips = [false; 3];
        for _ in 0..40 {
            pass(&mut stage, 0.5);
            let shifts = shifts(&rows(&mut stage), &still);
            assert!(
                shifts.is_sorted_by(|above, below| above >= below),
                "{shifts:?}"
            );
            assert!(shifts[27..].iter().all(|&k| k == 0), "{shifts:?}");
            tips[shifts[1]] = true;
        }
        // At rest, in a breeze and in a gust.
        assert_eq!(tips, [true; 3]);

        stage
            .app()
            .world_mut()
            .resource_mut::<Time<Virtual>>()
            .pause();
        pass(&mut stage, 0.5);
        let paused = rows(&mut stage);
        for _ in 0..8 {
            pass(&mut stage, 0.5);
            assert!(rows(&mut stage) == paused);
        }
    }
}
