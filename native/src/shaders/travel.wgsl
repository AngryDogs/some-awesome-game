// Faster-than-light travel effects, drawn additively.
// mode 0: hyperspace tunnel (inside of a cylinder): rushing blue-white light streaks.
// mode 1: wormhole (inside of a cylinder): a twisting, rippling blue tube.
// mode 2: hyperspace window (a disc): a swirling vortex with a white-hot core.

#import bevy_pbr::{forward_io::VertexOutput, mesh_view_bindings::globals}

struct TravelParams {
    mode: vec4<f32>,  // x: mode, y: intensity, z: speed, w: open amount (window)
    extra: vec4<f32>, // x: 1 = full detail (front window layer), 0 = glow and smoke only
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

// A cheaper fbm (three octaves) for the window's back layers.
fn fbm_lo(p: vec2<f32>) -> f32 {
    return noise(p) * 0.57 + noise(p * 2.03 + vec2<f32>(3.1, 1.7)) * 0.29 + noise(p * 4.1 + vec2<f32>(9.4, 5.2)) * 0.14;
}

// Thin branching veins: ridged noise (sharp creases where the noise crosses its middle),
// several octaves, in polar coordinates stretched outward so the veins radiate and curl.
fn veins(ang: f32, r: f32, warp: vec2<f32>, t: f32) -> f32 {
    var s = 0.0;
    var amp = 1.0;
    var na = 24.0;
    var nr = 3.0;
    let lr = log(max(r, 0.01));
    for (var i = 0; i < 4; i++) {
        let a = ang + warp.x * (0.05 + 0.04 * f32(i)) * r;
        let n = noise_wrap(vec2<f32>(a * na, lr * nr - t * (0.25 + 0.1 * f32(i)) + warp.y * 2.0 + f32(i) * 3.7), na);
        let ridge = 1.0 - abs(n * 2.0 - 1.0);
        s += pow(ridge, 10.0 + 4.0 * f32(i)) * amp;
        amp *= 0.7;
        na *= 2.0;
        nr *= 1.8;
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
        // Cost matters: the window can fill the screen, in three layers. Pixels outside its
        // ragged outline return at once; only the front layer draws lightning and fine veins;
        // each bolt is skipped unless it passes near the pixel.
        let q = (in.uv - 0.5) * 2.0;
        let r = length(q);
        let open = travel.mode.w;
        if (r > 0.99 || open < 0.001) {
            return vec4<f32>(0.0);
        }
        let ang = atan2(q.y, q.x) / 6.2831853 + 0.5;
        // A ragged outline, not a clean disc: the edge reaches out and pulls in, and the glow
        // inside falls off well before the quad's edge.
        let edge_n = fbm_wrap(vec2<f32>(ang * 9.0, t * 0.15), 9.0) * 0.7 + noise_wrap(vec2<f32>(ang * 31.0, 3.3 + t * 0.2), 31.0) * 0.3;
        let edge = 0.45 + edge_n * 0.5;
        let shape = (1.0 - smoothstep(edge * 0.55, edge, r)) * (1.0 - smoothstep(0.85, 0.99, r)) * smoothstep(0.0, 0.05, open);
        if (shape <= 0.0) {
            return vec4<f32>(0.0);
        }
        let detail = travel.extra.x > 0.5;
        let ring_k = clamp(mode - 2.0, 0.0, 1.0);
        let reach = 0.25 + open * 0.75;
        let cream = vec3<f32>(1.0, 0.98, 0.9);
        let pale = vec3<f32>(0.72, 0.85, 0.66);
        let green = vec3<f32>(0.45, 0.62, 0.4);
        // Domain warp shared by the veins, wisps and the smoke ring, so they curl together.
        var warp: vec2<f32>;
        if (detail) {
            warp = vec2<f32>(fbm(q * 2.5 + vec2<f32>(t * 0.1, 0.0)), fbm(q * 2.5 + vec2<f32>(5.2, -t * 0.08))) - 0.5;
        } else {
            warp = vec2<f32>(fbm_lo(q * 2.5 + vec2<f32>(t * 0.1, 0.0)), fbm_lo(q * 2.5 + vec2<f32>(5.2, -t * 0.08))) - 0.5;
        }
        var w = warp;
        var vein = 0.0;
        var bolts = 0.0;
        let frame = floor(globals.time * 14.0);
        if (detail) {
            let warp2 = vec2<f32>(fbm(q * 7.0 + warp * 3.0), fbm(q * 7.0 + vec2<f32>(1.7, 9.2) - warp * 3.0)) - 0.5;
            w = warp + warp2 * 0.5;
            // A web of thin bright veins radiating from the core, fading with distance.
            vein = veins(ang, r, w, t) * exp(-r / (0.3 * reach)) * smoothstep(0.03, 0.12, r);
            // Lightning: many thin, jagged, forking bolts, each lasting a few frames.
            if (r > 0.04) {
                let width = 0.0009 + 0.0018 * (1.0 - r);
                for (var k = 0; k < 30; k++) {
                    let kf = f32(k) + travel.mode.z * 7.0;
                    let seed = vec2<f32>(kf * 3.17, frame + kf * 1.3);
                    let a0 = hash(seed);
                    let reach_k = 0.3 + 0.7 * hash(seed + 5.0);
                    // Cheap tests first: is the bolt on, does it reach this far, and is the
                    // pixel within the widest swing of the bolt and its fork?
                    if (hash(seed + 11.0) < 0.35 || r > reach_k * reach || abs(fract(ang - a0 + 0.5) - 0.5) > 0.16) {
                        continue;
                    }
                    let jag = (noise(vec2<f32>(r * 11.0 + kf * 4.0, frame * 0.7)) * 0.7 + noise(vec2<f32>(r * 23.0 + kf * 9.0, frame * 0.7 + 3.0)) * 0.3 - 0.5) * 0.18
                        + (noise(vec2<f32>(r * 70.0, kf + frame)) - 0.5) * 0.03;
                    let d = abs(fract(ang - a0 - jag * r + 0.5) - 0.5) * 6.2831853 * r;
                    let on = (1.0 - smoothstep(reach_k * reach * 0.7, reach_k * reach, r)) * smoothstep(0.04, 0.09, r);
                    bolts += (exp(-d * d / (width * width)) + 0.15 * exp(-d * d / (width * width * 14.0))) * on;
                    let fork_at = 0.15 + 0.35 * hash(seed + 17.0);
                    if (r > fork_at && hash(seed + 29.0) >= 0.35) {
                        let fa = a0 + jag * r + (hash(seed + 23.0) - 0.5) * 0.08 * (r - fork_at) / max(r, 0.01);
                        let fd = abs(fract(ang - fa + 0.5) - 0.5) * 6.2831853 * r;
                        bolts += exp(-fd * fd / (width * width * 0.5)) * on * (1.0 - smoothstep(fork_at + 0.12, fork_at + 0.3, r)) * 0.7;
                    }
                }
            }
        }
        // Soft smoky wisps between the veins.
        let wq = q * 3.0 + w * 2.5 + vec2<f32>(t * 0.12, -t * 0.08);
        let wisps = select(fbm_lo(wq), fbm(wq), detail);
        let smoke_in = smoothstep(0.35, 0.75, wisps) * exp(-r / (0.22 * reach)) * smoothstep(0.02, 0.1, r);
        // The big soft bloom and the glaring core.
        let halo = exp(-r * r / (0.09 * reach * reach)) * 0.9 + exp(-r / (0.2 * reach)) * 0.35;
        let core = exp(-r * r / (0.012 * (0.4 + open * 0.6)));
        let sparkle = select(0.0, step(0.99, hash(floor(q * 220.0) + frame)) * exp(-r * 3.0) * 1.2, detail);
        let burst = pale * halo * 1.1 + pale * smoke_in * 0.5 + mix(pale, cream, 0.5) * vein * 1.3 + cream * core * 6.0 + vec3<f32>(0.92, 0.97, 1.0) * bolts * 3.0 + cream * sparkle;
        c = burst;
        if (ring_k > 0.0) {
            // The ring of smoke round a dark hole, spreading as it thins.
            let ring_r = 0.38 + ring_k * 0.22;
            let sq = q * 3.5 + w * 3.0 + vec2<f32>(t * 0.2, 0.0);
            var smoke: f32;
            if (detail) {
                smoke = fbm(sq) * 0.6 + fbm(q * 9.0 - w * 2.0) * 0.4;
            } else {
                smoke = fbm_lo(sq) * 0.6 + fbm_lo(q * 9.0 - w * 2.0) * 0.4;
            }
            let band = exp(-pow((r - ring_r - (smoke - 0.5) * 0.25) / (0.14 + ring_k * 0.08), 2.0));
            let wisp = smoothstep(0.35, 0.8, smoke);
            var strands = 0.0;
            if (detail) {
                let fine_n = fbm(q * 16.0 + w * 6.0);
                strands = pow(1.0 - abs(fine_n * 2.0 - 1.0), 6.0);
            }
            let ring = (pale * 0.7 + green * 0.6) * band * (0.25 + wisp * 0.9 + strands * 0.9) * (1.0 - ring_k * 0.85);
            c = mix(burst, ring + burst * 0.15, smoothstep(0.0, 0.35, ring_k));
        }
        c *= shape;
    }
    // Additive: Bevy blends "add" as premultiplied alpha, so alpha must be 0.
    return vec4<f32>(c * intensity, 0.0);
}
