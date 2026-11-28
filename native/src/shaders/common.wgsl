// Shared noise helpers for the game's procedural surfaces.
#define_import_path game::common

#import bevy_pbr::mesh_functions::get_world_from_local

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn hash33(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash31(i);
    let b = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let c = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let d = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let e = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let g = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let h = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let k = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(mix(mix(a, b, u.x), mix(c, d, u.x), u.y), mix(mix(e, g, u.x), mix(h, k, u.x), u.y), u.z);
}

fn fbm3(p: vec3<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        sum += noise3(q) * amp;
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 4.1);
        amp *= 0.5;
    }
    return sum;
}

// Cellular noise: distances to the nearest and second-nearest feature points, and the
// nearest cell's random value.
fn voronoi3(p: vec3<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    var f1 = 8.0;
    var f2 = 8.0;
    var id = 0.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let o = vec3<f32>(f32(x), f32(y), f32(z));
                let r = o + hash33(i + o) - f;
                let d = dot(r, r);
                if (d < f1) {
                    f2 = f1;
                    f1 = d;
                    id = hash31(i + o + 7.0);
                } else if (d < f2) {
                    f2 = d;
                }
            }
        }
    }
    return vec3<f32>(sqrt(f1), sqrt(f2), id);
}

// Position in the mesh's own frame (rotation and translation removed, any scale kept per
// axis as 1/scale), so surface detail sticks to a moving, turning object.
fn object_position(instance: u32, world: vec3<f32>) -> vec3<f32> {
    let m = get_world_from_local(instance);
    let d = world - m[3].xyz;
    return vec3<f32>(
        dot(m[0].xyz, d) / dot(m[0].xyz, m[0].xyz),
        dot(m[1].xyz, d) / dot(m[1].xyz, m[1].xyz),
        dot(m[2].xyz, d) / dot(m[2].xyz, m[2].xyz),
    );
}

// The same, but keeping world units (only rotation and translation removed).
fn object_position_world_units(instance: u32, world: vec3<f32>) -> vec3<f32> {
    let m = get_world_from_local(instance);
    let d = world - m[3].xyz;
    return vec3<f32>(
        dot(normalize(m[0].xyz), d),
        dot(normalize(m[1].xyz), d),
        dot(normalize(m[2].xyz), d),
    );
}

fn object_normal(instance: u32, n: vec3<f32>) -> vec3<f32> {
    let m = get_world_from_local(instance);
    return normalize(vec3<f32>(dot(normalize(m[0].xyz), n), dot(normalize(m[1].xyz), n), dot(normalize(m[2].xyz), n)));
}

// Bump mapping from a scalar height field using screen-space derivatives (Mikkelsen 2010).
fn bump_normal(n: vec3<f32>, world: vec3<f32>, height: f32, strength: f32) -> vec3<f32> {
    let dpx = dpdx(world);
    let dpy = dpdy(world);
    let dhx = dpdx(height) * strength;
    let dhy = dpdy(height) * strength;
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let grad = sign(det) * (dhx * r1 + dhy * r2);
    return normalize(abs(det) * n - grad);
}
