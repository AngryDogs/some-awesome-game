// Stargate event horizon and kawoosh.
// mode 0, the "puddle" (a disc): a shimmering, rippling blue surface. Waves run in from the
// rim and out from the centre, light dances over it like caustics on water, and the rim
// glows. `phase` > 0 makes it churn and brighten while it forms and settles.
// mode 1, the kawoosh (a surface of revolution bursting out of the gate): a turbulent,
// swirling vortex of the same water-like energy, brightest at its core.

#import bevy_pbr::{forward_io::VertexOutput, mesh_view_bindings::{view, globals}}

struct HorizonParams {
    mode: vec4<f32>, // x: mode, y: brightness, z: phase (forming / unstable 0..1), w: fade
}
@group(2) @binding(0) var<uniform> horizon: HorizonParams;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        s += noise(q) * a;
        q = q * 2.02 + vec2<f32>(1.3, 7.1);
        a *= 0.5;
    }
    return s;
}

// Caustic-like bright network: where several warped noise layers line up.
fn caustics(p: vec2<f32>, t: f32) -> f32 {
    let w1 = fbm(p * 1.3 + vec2<f32>(t * 0.15, -t * 0.11));
    let w2 = fbm(p * 1.7 + vec2<f32>(-t * 0.13, t * 0.17) + w1 * 1.5);
    let lines = 1.0 - abs(w2 * 2.0 - 1.0);
    return pow(lines, 7.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let bright = horizon.mode.y;
    let phase = horizon.mode.z;

    if (horizon.mode.x < 0.5) {
        let q = (in.uv - 0.5) * 2.0;
        let r = length(q);
        if (r > 1.0) {
            discard;
        }
        let ang = atan2(q.y, q.x);
        // Deep royal blue, a little lighter toward the middle where the light comes through.
        let deep = vec3<f32>(0.05, 0.07, 0.32);
        let lit = vec3<f32>(0.16, 0.22, 0.7);
        let centre = vec2<f32>(0.0, -0.12);
        let glow_r = length(q - centre);
        var c = mix(deep, lit, exp(-glow_r * glow_r * 2.2));
        // Ripple field: slow swells running in from the rim plus drifting noise.
        let swell = sin(r * 22.0 + t * 1.6 + fbm(q * 2.0 + t * 0.1) * 4.0) * 0.5 + 0.5;
        c *= 0.97 + swell * 0.06;
        // Glints: short, sharp white flecks of reflected light, stretched along circles
        // around the centre, twinkling as the surface moves.
        // Scattered at random, each stretched along a slowly turning flow direction.
        let turn = ang * 0.8 + fbm(q * 1.8 + t * 0.12) * 3.0;
        let cs = vec2<f32>(cos(turn), sin(turn));
        let along = vec2<f32>(dot(q, cs), dot(q, vec2<f32>(-cs.y, cs.x)));
        let drift = vec2<f32>(t * 0.08, -t * 0.05) + fbm(q * 4.0 + t * 0.3) * 0.25;
        let fleck_a = noise((along + drift) * vec2<f32>(16.0, 42.0));
        let fleck_b = noise((along - drift) * vec2<f32>(26.0, 70.0) + 17.0);
        let flecks = smoothstep(0.78, 0.9, fleck_a) * 0.9 + smoothstep(0.84, 0.93, fleck_b) * 0.6;
        let twinkle = 0.6 + 0.4 * sin(t * 3.0 + fleck_a * 40.0);
        let density = 0.35 + 1.2 * exp(-glow_r * glow_r * 1.6);
        c += vec3<f32>(0.9, 0.94, 1.0) * flecks * twinkle * density * (1.0 + phase * 1.5);
        // Unsettled while forming: churning brighter rings.
        c += vec3<f32>(0.4, 0.55, 1.0) * phase * pow(sin(r * 30.0 - t * 12.0 + fbm(q * 5.0) * 8.0) * 0.5 + 0.5, 8.0) * 0.25;
        // A faint lighter rim where it meets the ring.
        c += vec3<f32>(0.25, 0.35, 0.9) * smoothstep(0.9, 1.0, r) * 0.4;
        c *= bright;
        return vec4<f32>(c, 1.0);
    }

    // Kawoosh: a dense, billowing mass of pale blue foam, lit from the front, with
    // cauliflower-like puffs churning outward. uv.x goes around, uv.y from the gate (0) to
    // the front (1).
    let a = in.uv.x;
    let z = in.uv.y;
    let flow = vec2<f32>(a * 18.0, z * 9.0 - t * 3.0);
    let warp = fbm(flow * 0.7 + t * 0.3);
    let puffs = fbm(flow * 1.6 + warp * 1.8);
    let curls = 1.0 - abs(fbm(flow * 3.5 + warp * 2.5) * 2.0 - 1.0);
    let billow = clamp((puffs * 0.75 + curls * 0.45 - 0.5) * 1.8 + 0.5, 0.0, 1.0);
    let n = normalize(in.world_normal);
    let v = normalize(view.world_position - in.world_position.xyz);
    let facing = max(dot(n, v), 0.0);
    // Light tops of the puffs, deep blue in the folds between them.
    let fold = vec3<f32>(0.18, 0.38, 0.85);
    let mid = vec3<f32>(0.55, 0.75, 1.0);
    let top = vec3<f32>(0.95, 0.98, 1.0);
    var c = mix(fold, mid, smoothstep(0.25, 0.6, billow));
    c = mix(c, top, smoothstep(0.62, 0.85, billow) * (0.5 + facing * 0.6));
    c *= 0.75 + facing * 0.5;
    // Brighter where it pours out of the gate.
    c += vec3<f32>(0.3, 0.5, 1.0) * (1.0 - z) * 0.25;
    return vec4<f32>(c * bright, 1.0);
}
