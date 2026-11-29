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
    color: vec4<f32>,  // rgb: shield colour, a: shield level (0 = down, 1 = up), scales everything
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
    let rim = pow(1.0 - facing, 2.5);

    let dir = normalize(object_position(in.instance_index, world));
    // Energy texture: soft moving mist, used to give the glow some substance.
    let mist = fbm3(dir * 3.0 + vec3<f32>(t * 0.3, -t * 0.2, t * 0.15));
    let streaks = smoothstep(0.4, 0.85, fbm3(dir * 7.0 + mist * 2.0 - t * 0.4));
    let energy = 0.55 + mist * 0.5 + streaks * 0.6;
    let grain = step(0.97, noise3(dir * 110.0 + t * 5.0)) * shield.state.w;

    // Each impact: a bright golden-white glow where it struck, and a wave of light that
    // runs out from it and all the way round the shield, fading as it goes.
    var glow = 0.0;
    var wave = 0.0;
    var heat = 0.0;
    for (var i = 0; i < 6; i++) {
        let h = shield.hits[i];
        if (h.w < 1.0) {
            let ang = acos(clamp(dot(dir, h.xyz), -1.0, 1.0));
            let fade = 1.0 - h.w;
            let core = exp(-ang * ang / (0.05 + h.w * 0.25));
            glow += core * fade * 3.0;
            heat += core * fade;
            let front = h.w * 3.3;
            wave += exp(-pow((ang - front) / (0.18 + h.w * 0.2), 2.0)) * fade * 1.6;
        }
    }
    let flash = shield.state.x;
    // At rest: just a faint shimmer at the edge. Hits: glow + travelling wave + a soft
    // whole-shell flash, all shaped by the energy texture and brightest at the edges.
    let idle = level * (shield.state.y + shield.state.z * rim * (0.6 + mist * 0.6));
    let lit = (glow + wave * (0.6 + rim) + flash * (0.15 + rim * 0.8)) * energy + grain * (wave + glow);
    let warm = vec3<f32>(1.0, 0.86, 0.5);
    let color = mix(shield.color.rgb, warm, clamp(heat * 0.8, 0.0, 0.8));
    // Additive: Bevy blends "add" as premultiplied alpha, so alpha must be 0.
    // The level also scales the impacts (a ship's raised shield is 1; the city's huge bubble
    // is turned down so a volley doesn't white out the view).
    return vec4<f32>(color * (idle + lit * level), 0.0);
}
