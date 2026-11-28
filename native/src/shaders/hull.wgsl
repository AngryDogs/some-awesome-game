// Procedural hull plating for ship models that come without textures.
// Style 0 (Tau'ri: F-302, X-303): naval-grey plates of varying width in staggered rows,
// recessed seams, rivet lines, darker armour bands, grime, and rows of lit windows on big ships.
// Style 1 (Ancient: Puddle Jumper): large smooth bronze-grey panels with faint seams and
// subtle flowing tone, no rivets; lit windows if asked for (Aurora).
// Projected from three axes in the ship's own frame, so the plating sticks to the ship.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}
#import game::common::{hash21, fbm3, noise3, object_position_world_units, object_normal, bump_normal}

struct HullParams {
    base: vec4<f32>,    // rgb: main paint, a: roughness
    accent: vec4<f32>,  // rgb: armour band paint, a: metallic
    lights: vec4<f32>,  // rgb: window light colour, a: window density (0 = none)
    shape: vec4<f32>,   // x: plate size in world units, y: style, z: seam depth, w: seed
}
@group(2) @binding(100) var<uniform> hull: HullParams;

struct Plate {
    seam: f32,
    tone: f32,
    rivet: f32,
    window: f32,
    band: f32,
}

fn plate(uv: vec2<f32>, size: f32, seed: f32, aa: f32, ancient: f32) -> Plate {
    var out: Plate;
    let row_h = size * mix(0.55, 1.4, ancient);
    let row = floor(uv.y / row_h);
    let rh = hash21(vec2<f32>(row, seed));
    let w = size * (0.8 + rh * 1.1) * mix(1.0, 2.2, ancient);
    let x = uv.x + rh * 17.0 * size;
    let col = floor(x / w);
    let f = vec2<f32>(fract(x / w) * w, fract(uv.y / row_h) * row_h);
    let d = min(min(f.x, w - f.x), min(f.y, row_h - f.y));
    let seam_w = size * mix(0.02, 0.012, ancient);
    out.seam = 1.0 - smoothstep(seam_w, seam_w + aa, d);
    out.tone = hash21(vec2<f32>(col, row + seed * 7.0));
    // Rivet lines a little inside the top and bottom edges of each plate.
    let rs = size * 0.11;
    let rx = fract(f.x / rs) * rs - rs * 0.5;
    let ry = min(f.y, row_h - f.y) - seam_w * 3.5;
    let rr = size * 0.013;
    out.rivet = (1.0 - smoothstep(rr, rr + aa, length(vec2<f32>(rx, ry)))) * (1.0 - ancient);
    // Window rows: a few rows carry small lit rectangles.
    let lit_row = step(hash21(vec2<f32>(row, seed + 3.0)), hull.lights.a);
    let ws = size * 0.2;
    let wi = floor(f.x / ws);
    let wx = fract(f.x / ws);
    let wy = f.y / row_h;
    let on = step(0.45, hash21(vec2<f32>(col * 13.0 + wi, row + 0.5)));
    out.window = lit_row * on * step(0.3, wx) * step(wx, 0.7) * step(0.42, wy) * step(wy, 0.6);
    out.band = step(hash21(vec2<f32>(row, seed + 9.0)), 0.16) * (1.0 - ancient);
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xyz;
    let p = object_position_world_units(in.instance_index, world);
    let n = object_normal(in.instance_index, normalize(in.world_normal));
    let size = hull.shape.x;
    let ancient = hull.shape.y;
    let seed = hull.shape.w;
    let aa = length(fwidth(p)) * 0.7 + 1e-4;

    // Triplanar blend of the plate pattern.
    var wts = pow(abs(n), vec3<f32>(6.0));
    wts = wts / (wts.x + wts.y + wts.z);
    let px = plate(p.zy, size, seed, aa, ancient);
    let py = plate(p.xz, size, seed + 11.0, aa, ancient);
    let pz = plate(p.xy, size, seed + 23.0, aa, ancient);
    let seam = px.seam * wts.x + py.seam * wts.y + pz.seam * wts.z;
    let tone = px.tone * wts.x + py.tone * wts.y + pz.tone * wts.z;
    let rivet = px.rivet * wts.x + py.rivet * wts.y + pz.rivet * wts.z;
    let window = px.window * wts.x + py.window * wts.y + pz.window * wts.z;
    let band = px.band * wts.x + py.band * wts.y + pz.band * wts.z;

    // Paint: per-plate tone, armour bands, large-scale grime and streaks.
    let grime = fbm3(p / (size * 3.0) + seed);
    let streak = noise3(vec3<f32>(p.x / (size * 0.4), p.y / (size * 6.0), p.z / (size * 0.4)));
    var color = mix(hull.base.rgb, hull.accent.rgb, band);
    color *= mix(0.9, 1.08, tone) * mix(0.8, 1.05, grime) * mix(0.94, 1.0, streak);
    color = mix(color, color * 0.45, seam * 0.8);
    color = mix(color, color * 1.25, rivet);
    // Ancient finish: a soft bronze sheen that flows along the hull.
    let sheen = smoothstep(0.35, 0.75, fbm3(p / (size * 5.0) + 3.0));
    color = mix(color, color * vec3<f32>(1.08, 0.98, 0.86), sheen * ancient);

    pbr_input.material.base_color = vec4<f32>(color, 1.0);
    pbr_input.material.perceptual_roughness = clamp(hull.base.a + (grime - 0.5) * 0.25 + seam * 0.2 - ancient * 0.12, 0.15, 1.0);
    pbr_input.material.metallic = hull.accent.a;
    pbr_input.material.emissive = vec4<f32>(hull.lights.rgb * window * 3.0, 1.0);

    // Recessed seams, raised rivets.
    let height = -seam + rivet * 0.6;
    pbr_input.N = bump_normal(pbr_input.N, world, height, hull.shape.z);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
