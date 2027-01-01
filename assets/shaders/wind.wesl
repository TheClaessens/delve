// Trees sway in the wind: each row of the art moves sideways by whole art pixels, more toward
// the top. See src/wind.rs.
import bevy_sprite_render::{
    mesh2d::{functions::get_world_from_local, vertex_output::VertexOutput, view_bindings::globals},
    sprite_mesh::functions::sample_final_color,
};

const ART_PIXEL: f32 = 3.0;
const TILE: f32 = 48.0;
// The sprite is this much wider than the art on each side, as set in src/wind.rs.
const MARGIN: f32 = 2.0;
const WIDTH: f32 = 16.0 + 2.0 * MARGIN;
const ROWS: f32 = 32.0;
// The crown ends above this row. It and the trunk below it never move.
const TRUNK: f32 = 27.0;
const TAU: f32 = 6.2831853;

// A wave that repeats a whole number of times an hour, because the clock wraps after one.
fn wave(per_hour: f32, turn: f32) -> f32 {
    return sin(TAU * (per_hour * globals.time / 3600.0 + turn));
}

// How far the top of a tree leans, in art pixels. At most one in a breeze, two in a gust.
fn lean(foot: vec2<f32>) -> f32 {
    let tile = foot / TILE;
    // Neighbours are a little out of step.
    let own = fract(sin(dot(round(tile), vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let breeze = 0.3 + 0.4 * wave(600.0, own * 0.3 - tile.x / 14.0);
    // Gusts cross the map to the east, about two tiles a second, and differ in strength.
    let across = (tile.x + 0.35 * tile.y) / 30.0;
    let front = max(wave(240.0, -across), 0.0);
    let strength = 1.1 + 0.3 * wave(80.0, -across);
    return breeze + strength * front * front * front;
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let world = get_world_from_local(mesh.instance_index);
    // A tree that falls or grows is tipped or scaled, and holds still.
    let resting = all(world[0].xy == vec2<f32>(1.0, 0.0)) && all(world[1].xy == vec2<f32>(0.0, 1.0));
    var shift = 0.0;
    if resting {
        let height = saturate((TRUNK - floor(mesh.uv.y * ROWS)) / TRUNK);
        shift = round(lean(world[3].xy) * height * height);
    }
    let column = mesh.uv.x * WIDTH - shift;
    let color = sample_final_color(vec2<f32>(column / WIDTH, mesh.uv.y), mesh.instance_index);
    // The margin would otherwise show the neighbouring tiles of the sheet.
    let inside = column > MARGIN && column < WIDTH - MARGIN;
    return select(vec4<f32>(0.0), color, inside);
}
