// Engine exhaust: a soft, turbulent plume like the ships' engines on screen. Brightest and
// whitest at the nozzle, with faint shock diamonds, turbulent wisps drifting back and a
// tail that fades out. Thicker-looking through its middle than at its edges (we see more
// glowing gas there), so it reads as a volume rather than a cone. Drawn additively.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
}
#import game::common::{noise3, fbm3}

struct PlumeParams {
    color: vec4<f32>,  // rgb: exhaust colour, a: brightness
    state: vec4<f32>,  // x: thrust 0..1, y: seed, z: length factor
}
@group(2) @binding(0) var<uniform> plume: PlumeParams;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let t = globals.time;
    let along = in.uv.y;
    let around = in.uv.x;
    let thrust = plume.state.x;
    let seed = plume.state.y;
    let n = normalize(in.world_normal) * select(-1.0, 1.0, is_front);
    let v = normalize(view.world_position - in.world_position.xyz);
    // How much gas the eye looks through here: most through the middle of the plume.
    let depth = pow(abs(dot(n, v)), 2.2);
    // Turbulence streaming back from the nozzle.
    let q = vec3<f32>(cos(around * 6.2832) * 1.5, sin(around * 6.2832) * 1.5, along * 5.0 - t * (9.0 + thrust * 8.0) + seed);
    let turb = fbm3(q);
    let wisps = smoothstep(0.35, 0.75, fbm3(q * 2.1 + 7.0));
    // Hot core near the nozzle, faint shock diamonds, a fading tail.
    let core = exp(-along * 5.0);
    let diamonds = pow(0.5 + 0.5 * cos(along * 34.0 - t * 2.0), 8.0) * exp(-along * 3.5) * thrust;
    // Fades in from the nozzle (no hard ring where the cone starts) and out at the tail.
    let tail = pow(1.0 - along, 2.2) * smoothstep(0.0, 0.18, along);
    let flicker = 0.9 + 0.1 * noise3(vec3<f32>(t * 30.0, seed, 0.0));
    var c = mix(plume.color.rgb, vec3<f32>(1.0, 0.97, 0.92), clamp(core * 0.8 + diamonds * 0.5, 0.0, 0.9));
    let k = depth * tail * (0.45 + turb * 0.6 + wisps * 0.35) * (core * 1.4 + 0.35 + diamonds * 0.8) * flicker;
    // Additive: Bevy blends "add" as premultiplied alpha, so alpha must be 0.
    return vec4<f32>(c * k * plume.color.a * (0.25 + thrust * 0.9), 0.0);
}
