use crate::{
    TILE,
    simulation::{EDGE, noise},
};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::sprite_render::{TileData, TilemapChunk, TilemapChunkTileData};

const SIDE: u32 = 2 * EDGE as u32 + 1;

// The column and row in `town.png` of the ground at a tile.
fn source(x: i32, y: i32) -> (u16, u16) {
    if x.abs() <= 4 && y.abs() <= 1 {
        let col = 1 + if x.abs() == 4 { x.signum() } else { 0 };
        (col as u16, (2 - y) as u16)
    } else if x == 0 || y == 0 {
        (7, 3)
    } else {
        match noise(x, y) % 41 {
            0 => (2, 0),
            1..=7 => (1, 0),
            _ => (0, 0),
        }
    }
}

pub fn spawn(commands: &mut Commands, images: &mut Assets<Image>) {
    // A tilemap needs the tiles as array layers. The sprites need the same file as a flat
    // sheet, and one path cannot be loaded both ways, so this is a separate copy.
    let sheet = Image::from_buffer(
        include_bytes!("../assets/town.png"),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::default(),
    )
    .expect("town.png is a valid picture");
    let columns = sheet.width() / 16;
    let tileset = sheet
        .create_stacked_array_from_2d_grid(sheet.height() / 16, columns)
        .expect("town.png is a grid of 16 pixel tiles");
    // Rows of the map from south to north.
    let tiles = (-EDGE..=EDGE)
        .flat_map(|y| (-EDGE..=EDGE).map(move |x| source(x, y)))
        .map(|(col, row)| Some(TileData::from_tileset_index(row * columns as u16 + col)))
        .collect();
    commands.spawn((
        TilemapChunk {
            chunk_size: UVec2::splat(SIDE),
            tile_display_size: UVec2::splat(TILE as u32),
            tileset: images.add(tileset),
            ..default()
        },
        TilemapChunkTileData(tiles),
        Transform::from_xyz(0., 0., -5.),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clearing_and_the_paths_cross_the_grass() {
        // The corners and the middle of the clearing.
        assert_eq!(source(-4, 1), (0, 1));
        assert_eq!(source(0, 0), (1, 2));
        assert_eq!(source(4, -1), (2, 3));
        for (x, y) in [(5, 0), (-EDGE, 0), (0, 2), (0, -EDGE)] {
            assert_eq!(source(x, y), (7, 3), "{x},{y}");
        }
        // Everything else is one of the three kinds of grass.
        for (x, y) in [(5, 1), (1, 2), (-EDGE, EDGE)] {
            assert!(matches!(source(x, y), (0..=2, 0)), "{x},{y}");
        }
    }
}
