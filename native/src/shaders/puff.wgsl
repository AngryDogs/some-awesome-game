// A soft round puff, for smoke, dust, fire and sparks. Drawn on a sphere, it fades out
// towards its rim (where we look through little of it), with a ragged, churning edge.
// Smoke is lit from the sun's side and darker on the far side, so trails and clouds have
// depth; fire glows, white-hot at its heart. Fire is drawn additively (alpha 0).

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
}
#import bevy_pbr::mesh_functions::get_tag
#import game::common::{fbm3, object_position}

// The material only says smoke or fire; each puff's colour and strength come from its
// MeshTag: sRGB 6 bits a channel (bits 0..17), strength 0..16 in bits 18..31.
struct PuffParams {
    color: vec4<f32>,
    mode: vec4<f32>,
}
@group(2) @binding(0) var<uniform> puff: PuffParams;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tag = get_tag(in.instance_index);
    let srgb = vec3<f32>(f32(tag & 63u), f32((tag >> 6u) & 63u), f32((tag >> 12u) & 63u)) / 63.0;
    let color = vec4<f32>(pow(srgb, vec3<f32>(2.2)), f32(tag >> 18u) / 16383.0 * 16.0);
    let world = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - world);
    let facing = clamp(dot(n, v), 0.0, 1.0);
    // Churning noise fixed to the puff (each puff differs by where it is in the world).
    let local = object_position(in.instance_index, world);
    let seed = fract(dot(world, vec3<f32>(0.013, 0.007, 0.011)));
    let churn = fbm3(local * 2.3 + seed * 17.0 + vec3<f32>(0.0, globals.time * 0.4, 0.0));
    let body = smoothstep(0.0, 0.95, facing * (0.5 + churn * 0.9)) * 0.85;
    if (puff.mode.x > 0.5) {
        // Fire: hot core, softer coloured glow outside.
        let heart = pow(facing, 3.0);
        let c = mix(color.rgb, vec3<f32>(1.0, 0.95, 0.85) * max(max(color.r, color.g), color.b), heart * 0.6);
        return vec4<f32>(c * body * (0.35 + heart) * color.a, 0.0);
    }
    // Smoke: lit on the sun's side (the scene light comes from above and to one side).
    let sun = normalize(vec3<f32>(0.6, 0.8, 0.35));
    let lit = 0.45 + 0.55 * clamp(dot(n, sun) * 0.5 + 0.5, 0.0, 1.0);
    let c = color.rgb * lit * (0.85 + churn * 0.3);
    return vec4<f32>(c, body * color.a);
}
