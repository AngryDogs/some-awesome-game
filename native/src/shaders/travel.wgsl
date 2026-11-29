// Faster-than-light travel effects, drawn additively.
// mode 0: hyperspace tunnel (inside of a cylinder): rushing blue-white light streaks.
// mode 1: wormhole (inside of a cylinder): a twisting, rippling blue tube.
// mode 2: hyperspace window (a disc): a swirling vortex with a white-hot core.

#import bevy_pbr::{forward_io::VertexOutput, mesh_view_bindings::globals}

struct TravelParams {
    mode: vec4<f32>,  // x: mode, y: intensity, z: speed, w: open amount (window)
}
@group(2) @binding(0) var<uniform> travel: TravelParams;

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

// Noise that wraps around in x with the given period (seamless around a tube).
fn noise_wrap(p: vec2<f32>, period: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let i0 = vec2<f32>(i.x - floor(i.x / period) * period, i.y);
    let i1x = i0.x + 1.0 - floor((i0.x + 1.0) / period) * period;
    return mix(mix(hash(i0), hash(vec2<f32>(i1x, i0.y)), u.x), mix(hash(i0 + vec2<f32>(0.0, 1.0)), hash(vec2<f32>(i1x, i0.y + 1.0)), u.x), u.y);
}

fn fbm_wrap(p: vec2<f32>, period: f32) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    var per = period;
    for (var i = 0; i < 4; i++) {
        s += noise_wrap(q, per) * a;
        q = q * 2.0 + vec2<f32>(0.0, 7.3);
        per *= 2.0;
        a *= 0.5;
    }
    return s;
}

fn fbm(p: vec2<f32>) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        s += noise(q) * a;
        q = q * 2.03 + vec2<f32>(3.1, 1.7);
        a *= 0.5;
    }
    return s;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time * travel.mode.z;
    let mode = travel.mode.x;
    let intensity = travel.mode.y;
    var c = vec3<f32>(0.0);

    if (mode < 0.5) {
        // Hyperspace: long thin streaks rushing past, a blue haze between them.
        let a = in.uv.x * 64.0;
        let z = in.uv.y;
        let streak = noise_wrap(vec2<f32>(a, z * 3.0 - t * 2.2), 64.0);
        let thin = pow(streak, 9.0) * 3.5;
        let wide = fbm_wrap(vec2<f32>(in.uv.x * 12.0, z * 1.5 - t * 0.9), 12.0);
        let haze = vec3<f32>(0.08, 0.22, 0.6) * (0.5 + wide);
        c = haze + vec3<f32>(0.75, 0.88, 1.0) * thin;
        // The far end glows white.
        c += vec3<f32>(0.7, 0.85, 1.0) * pow(z, 6.0) * 2.0;
    } else if (mode < 1.5) {
        // Wormhole: the tube twists, ripples run along it, bright filaments.
        let z = in.uv.y;
        let twist = in.uv.x + z * 1.6 + t * 0.12;
        let ripple = sin(z * 60.0 - t * 9.0 + fbm_wrap(vec2<f32>(twist * 8.0, z * 4.0), 8.0) * 5.0) * 0.5 + 0.5;
        let fil = pow(fbm_wrap(vec2<f32>(twist * 10.0, z * 6.0 - t * 1.5), 10.0), 3.0) * 3.0;
        c = vec3<f32>(0.04, 0.16, 0.55) + vec3<f32>(0.2, 0.5, 1.0) * ripple * 0.6 + vec3<f32>(0.6, 0.85, 1.0) * fil;
        c += vec3<f32>(0.8, 0.9, 1.0) * pow(z, 8.0) * 3.0;
    } else {
        // Hyperspace window, after the show: a glaring cream-white core in a pale green-white
        // glow, with soft smoky tendrils curling out from it and thin lightning crackling
        // through them. Once the ship is through, the core collapses into a turbulent ring
        // of pale green smoke round a dark hole, which spreads out and thins away.
        // mode.x - 2 is how far into that ring stage it is (0..1).
        let q = (in.uv - 0.5) * 2.0;
        let r = length(q);
        let open = travel.mode.w;
        let ring_k = clamp(mode - 2.0, 0.0, 1.0);
        let ang = atan2(q.y, q.x) / 6.2831853 + 0.5;
        let reach = 0.25 + open * 0.75;
        let cream = vec3<f32>(1.0, 0.98, 0.9);
        let pale = vec3<f32>(0.72, 0.85, 0.66);
        let green = vec3<f32>(0.45, 0.62, 0.4);
        // Smoky tendrils: domain-warped noise stretched outward, curling as they go.
        let warp = vec2<f32>(fbm(q * 3.0 + vec2<f32>(t * 0.12, 0.0)), fbm(q * 3.0 + vec2<f32>(5.2, -t * 0.1))) - 0.5;
        let qa = ang + warp.x * 0.12 * r;
        let tendril_a = noise_wrap(vec2<f32>(qa * 46.0, r * 2.2 - t * 0.5 + warp.y * 1.5), 46.0);
        let tendril_b = noise_wrap(vec2<f32>((qa + 0.31) * 90.0, r * 4.0 - t * 0.8), 90.0);
        let tendrils = (pow(tendril_a, 5.0) * 1.3 + pow(tendril_b, 9.0) * 0.9) * exp(-r / (0.3 * reach)) * smoothstep(0.02, 0.1, r);
        // Fine filaments, a glow and the core.
        let fine = noise_wrap(vec2<f32>((qa + warp.y * 0.05) * 320.0, r * 3.5 - t * 1.2), 320.0);
        let filaments = pow(fine, 14.0) * 2.0 * exp(-r / (0.28 * reach)) * smoothstep(0.03, 0.12, r);
        let wisps = fbm(q * 4.0 + warp * 2.0 + vec2<f32>(t * 0.15, -t * 0.1));
        let halo = exp(-r * r / (0.2 * reach * reach)) * (0.5 + wisps * 0.8);
        let core = exp(-r * r / (0.016 * (0.4 + open * 0.6)));
        // Lightning: many thin, jagged, forking bolts, each lasting a few frames.
        var bolts = 0.0;
        let frame = floor(globals.time * 12.0);
        for (var k = 0; k < 22; k++) {
            let kf = f32(k) + travel.mode.z * 7.0;
            let seed = vec2<f32>(kf * 3.17, frame + kf * 1.3);
            let a0 = hash(seed);
            let reach_k = 0.3 + 0.7 * hash(seed + 5.0);
            let jag = (fbm(vec2<f32>(r * 11.0 + kf * 4.0, frame * 0.7)) - 0.5) * 0.18 + (noise(vec2<f32>(r * 60.0, kf + frame)) - 0.5) * 0.035;
            let d = abs(fract(ang - a0 - jag * r + 0.5) - 0.5) * 6.2831853 * r;
            let width = 0.0015 + 0.003 * (1.0 - r);
            let on = step(0.25, hash(seed + 11.0)) * (1.0 - smoothstep(reach_k * reach * 0.7, reach_k * reach, r)) * smoothstep(0.03, 0.08, r);
            bolts += (exp(-d * d / (width * width)) + 0.2 * exp(-d * d / (width * width * 12.0))) * on;
            let fork_at = 0.2 + 0.35 * hash(seed + 17.0);
            let fa = a0 + jag * r + (hash(seed + 23.0) - 0.5) * 0.08 * (r - fork_at) / max(r, 0.01);
            let fd = abs(fract(ang - fa + 0.5) - 0.5) * 6.2831853 * r;
            let fork_on = on * step(fork_at, r) * step(0.4, hash(seed + 29.0)) * (1.0 - smoothstep(fork_at + 0.15, fork_at + 0.32, r));
            bolts += exp(-fd * fd / (width * width * 0.6)) * fork_on * 0.8;
        }
        let sparkle = step(0.985, hash(floor(q * 180.0) + frame)) * exp(-r * 3.0) * 1.5;
        let burst = pale * halo * 0.9 + pale * tendrils * 1.4 + cream * filaments + cream * core * 6.0 + vec3<f32>(0.92, 0.97, 1.0) * bolts * 4.5 + cream * sparkle;
        // The ring of smoke round a dark hole, spreading as it thins.
        let ring_r = 0.38 + ring_k * 0.22;
        let smoke = fbm(q * 3.5 + warp * 3.0 + vec2<f32>(t * 0.2, 0.0)) * 0.6 + fbm(q * 9.0 - warp * 2.0) * 0.4;
        let band = exp(-pow((r - ring_r - (smoke - 0.5) * 0.25) / (0.14 + ring_k * 0.08), 2.0));
        let wisp = smoothstep(0.35, 0.8, smoke);
        let ring = (pale * 0.7 + green * 0.6) * band * (0.4 + wisp * 1.1) * (1.0 - ring_k * 0.85);
        c = mix(burst, ring + burst * 0.15, smoothstep(0.0, 0.35, ring_k));
        c *= (1.0 - smoothstep(0.78, 1.0, r)) * smoothstep(0.0, 0.05, open);
    }
    // Additive: Bevy blends "add" as premultiplied alpha, so alpha must be 0.
    return vec4<f32>(c * intensity, 0.0);
}
