// Worn gear on the worker. Each place on the body is one layer over the worker, which shows the
// one cell of the piece worn there. An outfit is whatever lies on top of each other, so a new
// piece costs one cell and no outfit is ever drawn.
use super::*;
use catalog::Place;

#[derive(Component)]
pub struct WornLayer(Place);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, dress.after(draw));
}

// Above the worker, and below the trail of a swing and what is in the hand.
fn depth(place: Place) -> f32 {
    match place {
        Place::Body => 0.01,
        Place::Head => 0.02,
    }
}

fn worn_sprite(cell: u32, assets: &AssetServer) -> Sprite {
    tile(&assets.load("delve.png"), cell, 0, 1, WORKER_SIZE)
}

pub fn spawn_layers(c: &mut ChildSpawnerCommands) {
    for place in Place::ALL {
        c.spawn((
            WornLayer(place),
            Sprite::default(),
            Transform::from_xyz(0., 0., depth(place)),
            Visibility::Hidden,
        ));
    }
}

// The cells are aligned to the worker's, so a layer only copies what a child does not inherit.
fn dress(
    session: Res<Session>,
    assets: Res<AssetServer>,
    workers: Query<&Sprite, (With<Worker>, Without<WornLayer>)>,
    mut layers: Query<(&WornLayer, &mut Sprite, &mut Visibility)>,
) {
    let Ok(worker) = workers.single() else {
        return;
    };
    for (layer, mut sprite, mut visible) in &mut layers {
        let cell = session.0.worn.at(layer.0).and_then(Item::worn_cell);
        visible.set_if_neq(if cell.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let Some(cell) = cell else { continue };
        *sprite = Sprite {
            color: worker.color,
            flip_x: worker.flip_x,
            ..worn_sprite(cell, &assets)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_of_gear_has_a_cell_of_its_own() {
        let cells: Vec<u32> = Item::ALL.into_iter().filter_map(Item::worn_cell).collect();
        let gear = Item::ALL.into_iter().filter(|i| i.gear().is_some());
        assert_eq!(cells.len(), gear.count());
        for (i, cell) in cells.iter().enumerate() {
            assert!(!cells[..i].contains(cell), "cell {cell} is used twice");
        }
    }

    #[cfg(debug_assertions)]
    mod staged {
        use super::*;
        use crate::dev::stage::{FRAME, Stage};

        // The column of the cell that each place shows, in the order of `Place::ALL`.
        fn shown(stage: &mut Stage) -> [Option<u32>; 2] {
            stage.frame(FRAME, vec![]);
            let world = stage.app().world_mut();
            let mut layers = world.query::<(&WornLayer, &Sprite, &Visibility)>();
            assert_eq!(layers.iter(world).count(), Place::ALL.len());
            Place::ALL.map(|place| {
                let mut layers = layers.iter(world);
                let (_, sprite, visible) = layers.find(|(l, ..)| l.0 == place).unwrap();
                (*visible != Visibility::Hidden).then(|| sprite.rect.unwrap().min.x as u32 / 16)
            })
        }

        fn wear(stage: &mut Stage, place: Place, item: Option<Item>) {
            let mut session = stage.app().world_mut().resource_mut::<Session>();
            session.0.worn.put(place, item);
        }

        #[test]
        fn each_layer_shows_what_is_worn_in_its_place() {
            let mut stage = Stage::new(Game::default(), false).unwrap();
            assert_eq!(shown(&mut stage), [None, None]);
            wear(&mut stage, Place::Head, Some(Item::HideCap));
            assert_eq!(shown(&mut stage), [Some(30), None]);
            wear(&mut stage, Place::Body, Some(Item::HideVest));
            assert_eq!(shown(&mut stage), [Some(30), Some(31)]);
            wear(&mut stage, Place::Head, Some(Item::BoneHelm));
            assert_eq!(shown(&mut stage), [Some(32), Some(31)]);
            wear(&mut stage, Place::Head, None);
            assert_eq!(shown(&mut stage), [None, Some(31)]);
        }

        #[test]
        fn worn_gear_turns_flashes_and_blinks_with_the_worker() {
            let mut game = Game::default();
            game.worn.put(Place::Head, Some(Item::HideCap));
            game.worn.put(Place::Body, Some(Item::HideVest));
            (game.hurt, game.safe) = (2., SAFE);
            let mut stage = Stage::new(game, false).unwrap();
            let mut colors: Vec<Color> = vec![];
            let mut facings: Vec<bool> = vec![];
            for key in [KeyCode::KeyA, KeyCode::KeyD] {
                let world = stage.app().world_mut();
                let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
                keys.release_all();
                keys.press(key);
                for _ in 0..30 {
                    stage.frame(FRAME, vec![]);
                    let world = stage.app().world_mut();
                    let mut worker = world.query_filtered::<&Sprite, With<Worker>>();
                    let worker = worker.single(world).unwrap().clone();
                    let mut layers = world.query_filtered::<&Sprite, With<WornLayer>>();
                    for layer in layers.iter(world) {
                        assert_eq!(layer.color, worker.color);
                        assert_eq!(layer.flip_x, worker.flip_x);
                        assert_eq!(layer.custom_size, worker.custom_size);
                    }
                    if !colors.contains(&worker.color) {
                        colors.push(worker.color);
                    }
                    if !facings.contains(&worker.flip_x) {
                        facings.push(worker.flip_x);
                    }
                }
            }
            // Red, faint and as usual, and both ways.
            assert_eq!((colors.len(), facings.len()), (3, 2));
        }
    }
}
