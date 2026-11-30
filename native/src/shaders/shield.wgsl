// Energy shield, as on the Daedalus when it takes fire: the part of the bubble around the
// hits shows as a milky, cloudy pale blue-white haze with white flares where the shots
// strike. Almost invisible at rest. Drawn additively on both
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

    // Each impact, as on the Daedalus: a broad haze of the bubble around the hit lights up
    // as milky, cloudy pale blue-white haze (mottled, soft-edged, brightest toward the
    // bubble's edge where you look through more of it), with a small round white flare
    // where the shot struck. The rest of the bubble stays invisible.
    var haze = 0.0;
    var flare = 0.0;
    for (var i = 0; i < 6; i++) {
        let h = shield.hits[i];
        if (h.w < 1.0) {
            let ang = acos(clamp(dot(dir, h.xyz), -1.0, 1.0));
            let fade = 1.0 - h.w;
            // The haze spreads a little as it fades; its edge is broken up by the cloud.
            let reach = 0.32 + h.w * 0.22;
            let edge_n = fbm3(dir * 4.0 + h.xyz * 7.0 + t * 0.2);
            haze += exp(-pow(ang / (reach * (0.75 + edge_n * 0.5)), 2.0)) * fade * (0.6 + 0.4 * fade);
            // The flare: tight, round, white, dying fast.
            flare += exp(-ang * ang / (0.007 + h.w * 0.006)) * fade * fade * fade;
        }
    }
    // Several hits light the same area rather than stacking into a white-out.
    haze = 1.0 - exp(-haze * 1.2);
    // Milky clouds: big soft blotches with finer mottling, drifting slowly.
    let cloud = fbm3(dir * 5.0 + mist * 1.5 + vec3<f32>(t * 0.15, 0.0, -t * 0.1));
    let mottle = fbm3(dir * 16.0 - mist * 2.0 + t * 0.25);
    let milk = 0.08 + smoothstep(0.35, 0.85, cloud) * 1.3 + smoothstep(0.4, 0.8, mottle) * 0.5;
    let flash = shield.state.x;
    // At rest: a faint shimmer at the edge. Hits: the cloudy haze (brighter toward the
    // bubble's edge), the flare, and a soft whole-shell flash.
    let idle = level * (shield.state.y + shield.state.z * rim * (0.6 + mist * 0.6));
    let lit = haze * milk * (0.3 + rim * 1.0) + flare * 2.6 + flash * rim * 0.12 * energy + grain * haze * 0.5;
    let white = vec3<f32>(0.9, 0.95, 1.0);
    let color = mix(shield.color.rgb, white, clamp(0.45 + flare, 0.0, 1.0));
    // Additive: Bevy blends "add" as premultiplied alpha, so alpha must be 0.
    // The level also scales the impacts (a ship's raised shield is 1; the city's huge bubble
    // is turned down so a volley doesn't white out the view).
    return vec4<f32>(color * (idle + lit * level), 0.0);
}
