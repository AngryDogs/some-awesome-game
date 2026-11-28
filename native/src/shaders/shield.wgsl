// Energy shield, as seen on screen when a ship's shield takes fire: a soft, misty cloud of
// energy hugging the hull, bluish white over most of the shell and warm gold around the
// impact, with fine sparkling grain. Almost invisible at rest. Drawn additively on both
// faces of an ellipsoid.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
}
#import game::common::{object_position, fbm3, noise3}

struct ShieldParams {
    color: vec4<f32>,  // rgb: shield colour, a: shield level (0 = down, 1 = up)
    state: vec4<f32>,  // x: flash (0..1), y: idle brightness, z: edge brightness, w: sparkle
    hits: array<vec4<f32>, 6>, // xyz: hit direction on the unit shell, w: age 0..1 (>=1 = none)
}
@group(2) @binding(0) var<uniform> shield: ShieldParams;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let level = shield.color.a;
    let t = globals.time;
    let world = in.world_position.xyz;
    let n = normalize(in.world_normal) * select(-1.0, 1.0, is_front);
    let v = normalize(view.world_position - world);
    let facing = abs(dot(n, v));
    // Soft: the mist is thicker toward the edges but has no hard rim.
    let depth = 0.35 + pow(1.0 - facing, 1.6) * 0.9;

    let dir = normalize(object_position(in.instance_index, world));
    let mist = fbm3(dir * 2.6 + vec3<f32>(t * 0.25, -t * 0.18, t * 0.12));
    let wisps = smoothstep(0.35, 0.8, fbm3(dir * 5.5 + mist * 2.0 - t * 0.3));
    let cloud = mist * 0.6 + wisps * 0.8;
    let grain = step(0.965, noise3(dir * 90.0 + t * 4.0)) * shield.state.w;

    // Impacts: a broad glow around each hit, golden at its heart, spreading as it fades.
    var hit_glow = 0.0;
    var gold = 0.0;
    for (var i = 0; i < 6; i++) {
        let h = shield.hits[i];
        if (h.w < 1.0) {
            let ang = acos(clamp(dot(dir, h.xyz), -1.0, 1.0));
            let spread = 0.35 + h.w * 0.9;
            let fade = (1.0 - h.w) * (1.0 - h.w);
            let g = exp(-ang * ang / (spread * spread)) * fade;
            hit_glow += g;
            gold += exp(-ang * ang / (0.12 + h.w * 0.2)) * fade;
        }
    }
    let flash = shield.state.x;
    let idle = level * (shield.state.y * cloud + shield.state.z * pow(1.0 - facing, 3.0) * (0.5 + mist));
    let lit = (flash * 0.8 + hit_glow * 1.4) * cloud * depth + grain * (flash + hit_glow) * 2.0;
    let base = shield.color.rgb;
    let warm = vec3<f32>(1.0, 0.85, 0.45);
    let color = mix(base, warm, clamp(gold * 0.9, 0.0, 0.85));
    // Additive: Bevy blends "add" as premultiplied alpha, so alpha must be 0.
    return vec4<f32>(color * (idle + lit), 0.0);
}
