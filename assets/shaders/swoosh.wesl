// The trail of the axe: a crescent that is thick at the blade and thins out behind it, in
// whole art pixels. See src/swing.rs.
import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

const ART_PIXEL: f32 = 3.0;
// The square that holds the crescent, in art pixels. src/swing.rs has the same.
const SIZE: f32 = 48.0;
const TAU: f32 = 6.2831853;
// How thick the crescent is at the blade, in world pixels.
const THICK: f32 = 30.0;

// The angle and the distance of the tail from the middle, then how far the blade has turned
// since, and its distance.
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> arc: vec4<f32>;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let cell = floor(mesh.uv * SIZE) + 0.5 - SIZE / 2.0;
    let p = vec2<f32>(cell.x, -cell.y) * ART_PIXEL;
    let turn = (atan2(p.y, p.x) - arc.x) * sign(arc.z);
    // From 0 at the tail to 1 at the blade.
    let along = (turn - TAU * floor(turn / TAU)) / max(abs(arc.z), 0.001);
    let depth = (mix(arc.y, arc.w, along) - length(p)) / THICK;
    if along > 1.0 || depth < 0.0 || depth > along {
        discard;
    }
    // A bright edge, then air that thins out toward the middle and the tail.
    if depth < 0.3 * along {
        return vec4<f32>(1.0, 1.0, 1.0, 0.95);
    }
    return vec4<f32>(0.75, 0.9, 1.0, select(0.4, 0.7, depth < 0.65 * along));
}
