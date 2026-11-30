// Procedural paint for ship models that come without textures, after how each ship looks
// on screen (reference stills from the Stargate wiki):
//
// style 0, F-302: clean light-grey airframe, sparse panel lines and access hatches, a darker
//   nose cone and a dark metal engine section.
// style 1, Puddle Jumper: smooth grey-olive skin in big panels, crossed by dark recessed
//   grooves that run along the hull and step up and down.
// style 2, X-303 (Prometheus): weathered dark naval grey in irregular plates of mixed
//   shades, busy detail on some plates, rows of small cold-white windows along the sides.
// style 3, Aurora-class: dark gunmetal, very busy (plates, vents, raised boxes), with patches
//   of rust-brown plating and a few small warm lights.
// style 4, Asgard: smooth silver-grey metal with faint flowing panel lines.
//
// Plates come from a random recursive split of large cells, so no pattern repeats. All
// fine detail (seams, vents, windows) fades to its average as it shrinks below a pixel,
// so the paint holds still instead of sparkling when the ship is far away or moving.
// Mesh coordinates are the ship's own frame (bow at x = +0.5, 1 unit long).

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}
#import game::common::{hash21, fbm3, noise3, object_position, object_position_world_units, object_normal, bump_normal}

struct HullParams {
    base: vec4<f32>,    // rgb: main paint, a: roughness
    accent: vec4<f32>,  // rgb: second paint, a: metallic
    lights: vec4<f32>,  // rgb: window light colour, a: window density (0 = none)
    shape: vec4<f32>,   // x: plate size in world units, y: style, z: bump strength, w: seed
}
@group(2) @binding(100) var<uniform> hull: HullParams;

struct Plate {
    edge: f32,      // distance to the plate's nearest edge (world units)
    id: f32,        // random per plate
    size: vec2<f32>,
    local: vec2<f32>, // position inside the plate, from its corner
}

// Large cells of `cell` size, each split recursively into 1 to 5 plates of uneven size.
fn plate(uv: vec2<f32>, cell: f32, seed: f32) -> Plate {
    let c = floor(uv / cell);
    var lo = c * cell;
    var hi = lo + vec2<f32>(cell);
    var id = hash21(c + seed * 1.37);
    for (var level = 0; level < 4; level++) {
        let r = hash21(vec2<f32>(id * 97.0 + f32(level), seed));
        if (level > 0 && r < 0.22 * f32(level)) {
            break;
        }
        let size = hi - lo;
        var axis = 0;
        if (size.y > size.x * 1.25) {
            axis = 1;
        } else if (size.x <= size.y * 1.25 && hash21(vec2<f32>(id * 31.0, f32(level) + seed)) < 0.5) {
            axis = 1;
        }
        let t = mix(0.28, 0.72, hash21(vec2<f32>(id * 53.0 + f32(level) * 7.0, seed + 3.0)));
        if (axis == 0) {
            let s = lo.x + size.x * t;
            if (uv.x < s) { hi.x = s; id = fract(id * 1.618 + 0.13); } else { lo.x = s; id = fract(id * 2.414 + 0.71); }
        } else {
            let s = lo.y + size.y * t;
            if (uv.y < s) { hi.y = s; id = fract(id * 3.141 + 0.29); } else { lo.y = s; id = fract(id * 1.732 + 0.53); }
        }
    }
    var out: Plate;
    let a = uv - lo;
    let b = hi - uv;
    out.edge = min(min(a.x, a.y), min(b.x, b.y));
    out.id = id;
    out.size = hi - lo;
    out.local = a;
    return out;
}

// 1 where a line of half width w (world units) is, filtered over the pixel footprint `aa`.
// A line thinner than a pixel is drawn a pixel wide but fainter (so on average it keeps
// its weight and doesn't break up), and fades out once it is far thinner than a pixel.
fn line(d: f32, w: f32, aa: f32) -> f32 {
    let k = w / aa;
    let ww = max(w, aa * 0.5);
    let cover = 1.0 - smoothstep(ww - aa * 0.5, ww + aa * 0.5, d);
    return cover * min(1.0, k * 2.0) * smoothstep(0.04, 0.2, k);
}

// How much of detail this size survives at this distance (1 near, 0 far).
fn keep(size: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(size * 0.25, size * 1.2, aa);
}

// Rows of windows along a ship's sides: long lit strips broken into panes, like the window
// bands on the Tau'ri battleships (fading to an even glow far away). `side` is 1 on faces
// looking sideways.
fn window_rows(p2: vec2<f32>, side: f32, aa: f32, seed: f32, size: f32) -> f32 {
    let row_h = size * 0.6;
    let row = floor(p2.y / row_h);
    let fy = fract(p2.y / row_h);
    let lit_row = step(hash21(vec2<f32>(row, seed + 3.0)), hull.lights.a);
    let ww = size * 0.22;
    let wi = floor(p2.x / ww);
    let fx = fract(p2.x / ww);
    let run = floor(wi / 7.0);
    let on = step(0.3, hash21(vec2<f32>(run, row + seed))) * step(0.12, hash21(vec2<f32>(wi, row + seed * 2.0)));
    let window = lit_row * on * step(0.12, fx) * step(fx, 0.88) * step(0.42, fy) * step(fy, 0.6);
    let near = keep(size * 0.05, aa);
    // Far away only a faint glow is left.
    let average = lit_row * 0.7 * 0.76 * 0.03;
    return mix(average, window, near) * side;
}

struct Paint {
    color: vec3<f32>,
    height: f32,
    rough: f32,
    glow: vec3<f32>,
}

fn paint(p2: vec2<f32>, q: vec3<f32>, side: f32, aa: f32, seed: f32) -> Paint {
    let style = i32(hull.shape.y + 0.5);
    let size = hull.shape.x;
    var out: Paint;
    out.color = hull.base.rgb;
    out.height = 0.0;
    out.rough = hull.base.a;
    out.glow = vec3<f32>(0.0);

    let big = plate(p2, size * 4.0, seed);
    let small = plate(p2 + vec2<f32>(size * 0.37, size * 1.91), size * 1.3, seed + 5.0);
    let seam_w = size * 0.016;

    if (style == 0) {
        // F-302: airframe panels in a few shades of light grey, a second grey on some,
        // fine panel lines, access hatches and rivet rows, light on top and darker below.
        let seams = line(big.edge, seam_w, aa) * 0.9 + line(small.edge, seam_w * 0.7, aa) * 0.5;
        out.color *= mix(0.8, 1.12, big.id) * mix(0.93, 1.05, small.id);
        let second = step(0.7, fract(small.id * 5.7));
        out.color = mix(out.color, mix(hull.base.rgb, hull.accent.rgb, 0.35) * mix(0.9, 1.05, big.id), second * 0.8);
        let hatch = step(0.8, small.id) * line(abs(small.edge - size * 0.06), seam_w * 0.6, aa);
        let rivet_pitch = size * 0.12;
        let along = fract(select(small.local.x, small.local.y, small.size.y > small.size.x) / rivet_pitch) - 0.5;
        let rivets = line(length(vec2<f32>(along * rivet_pitch, small.edge - size * 0.03)), size * 0.008, aa) * keep(size * 0.03, aa);
        out.color = mix(out.color, out.color * 0.45, clamp(seams + hatch, 0.0, 1.0));
        out.color = mix(out.color, out.color * 0.75, rivets * 0.6);
        out.height = -seams - hatch * 0.6 + rivets * 0.3;
        // Dark nose cone, dark metal engine section, darker belly.
        let nose = smoothstep(0.38, 0.42, q.x);
        out.color = mix(out.color, hull.accent.rgb * 0.75, nose);
        let engine = (1.0 - smoothstep(-0.34, -0.3, q.x));
        out.color = mix(out.color, hull.accent.rgb * mix(0.55, 0.75, fbm3(q * 40.0)), engine);
        out.rough = mix(out.rough, 0.35, engine) + second * 0.1;
        out.color *= mix(1.04, 0.82, 1.0 - smoothstep(-0.1, 0.02, q.y));
        // The cockpit canopy (measured from the mesh): the pointed, framed glass just behind
        // the nose tip, x 0.19..0.42, narrowing toward the nose, on the top and the sloping
        // sides. Dark tinted glass split by a centre bar, a cross bar between the two seats
        // and a rim, the cockpit glowing faintly inside.
        let ck = clamp((q.x - 0.19) / 0.23, 0.0, 1.0);
        let half_w = mix(0.066, 0.034, ck);
        let floor_y = mix(0.05, 0.02, ck);
        let canopy = smoothstep(0.185, 0.2, q.x) * (1.0 - smoothstep(0.41, 0.425, q.x))
            * (1.0 - smoothstep(half_w - 0.006, half_w, abs(q.z))) * smoothstep(floor_y, floor_y + 0.008, q.y);
        let rim_d = min(min(q.x - 0.19, 0.42 - q.x), min(half_w - abs(q.z), q.y - floor_y));
        let bars = min(min(abs(q.z), abs(q.x - 0.3)), abs(q.x - 0.36) + step(0.02, abs(q.z)));
        let frame = max(line(bars * size * 25.0, seam_w * 1.6, aa), line(rim_d * size * 25.0, seam_w * 2.0, aa));
        out.color = mix(out.color, mix(vec3<f32>(0.008, 0.012, 0.02), out.color * 0.7, frame), canopy);
        out.rough = mix(out.rough, mix(0.18, 0.45, frame), canopy);
        out.glow = vec3<f32>(0.35, 0.55, 0.8) * canopy * (1.0 - frame) * 0.04;
    } else if (style == 1) {
        // Puddle Jumper: big smooth panels of brushed metal with darker edges, crossed by
        // deep grooves along the hull that step up and down.
        let seams = line(big.edge, seam_w * 0.9, aa) * 0.75;
        out.color *= mix(0.78, 1.12, big.id) * mix(0.94, 1.05, small.id);
        // Brushed grain along the hull, and panels darkening towards their edges.
        let grain = noise3(vec3<f32>(p2.x * 0.4, p2.y * 30.0, seed)) * keep(size * 0.02, aa);
        out.color *= 0.94 + grain * 0.1;
        out.color *= mix(0.82, 1.0, smoothstep(0.0, size * 0.35, big.edge));
        let band = size * 1.6;
        let lane = floor(p2.y / band);
        let step_at = floor(p2.x / (size * 5.0) + hash21(vec2<f32>(lane, seed)) * 3.0);
        let offset = (hash21(vec2<f32>(lane * 7.0 + step_at, seed)) - 0.5) * band * 0.5;
        let groove_d = abs(fract((p2.y + offset) / band) - 0.5) * band;
        let has = step(0.45, hash21(vec2<f32>(lane, seed + 2.0)));
        let groove = line(groove_d, size * 0.07, aa) * has;
        let groove_rim = line(abs(groove_d - size * 0.1), size * 0.012, aa) * has;
        out.color = mix(out.color, hull.accent.rgb * 0.3, clamp(groove * 0.95 + seams, 0.0, 1.0));
        out.color = mix(out.color, out.color * 1.25, groove_rim * 0.6);
        out.height = -groove * 2.0 - seams + groove_rim * 0.4;
        out.rough = clamp(out.rough + (big.id - 0.5) * 0.25 + groove * 0.3, 0.2, 1.0);
        // The windscreen filling the sloped nose (measured from the mesh: the nose spans
        // 0.2 either side): dark blue-tinted glass in a lighter frame, the cockpit glowing
        // faintly behind it.
        let screen = smoothstep(0.33, 0.36, q.x) * smoothstep(-0.05, -0.03, q.y) * (1.0 - smoothstep(0.055, 0.07, q.y)) * (1.0 - smoothstep(0.155, 0.175, abs(q.z)));
        let rim = smoothstep(0.3, 0.33, q.x) * (1.0 - screen) * step(-0.07, q.y) * step(q.y, 0.075) * step(abs(q.z), 0.19);
        out.color = mix(out.color, out.color * 1.25, rim);
        out.color = mix(out.color, vec3<f32>(0.02, 0.05, 0.09), screen);
        out.rough = mix(out.rough, 0.05, screen);
        out.glow = vec3<f32>(1.0, 0.78, 0.5) * screen * 0.05;
        // The drive pods (low on each side, towards the stern): glowing slots along them.
        let pod = step(0.235, abs(q.z)) * step(q.y, -0.005) * step(-0.46, q.x) * step(q.x, -0.01);
        let slot = line(abs(fract(q.x * 22.0) - 0.5) / 22.0 * size * 60.0, size * 0.06, aa) * step(abs(q.y + 0.075), 0.03);
        out.glow += vec3<f32>(0.5, 0.75, 1.0) * pod * slot * 1.2;
    } else if (style == 2 || style == 3) {
        // X-303 / Aurora: irregular plates of mixed shade, busy detail on some.
        let aurora = f32(style == 3);
        let seams = line(big.edge, seam_w * 1.3, aa) + line(small.edge, seam_w, aa) * 0.7;
        let shade = mix(0.5, 1.35, big.id) * mix(0.8, 1.15, small.id);
        out.color *= shade;
        // Two-tone plates: some plates in the second paint.
        let second = step(0.62, fract(big.id * 7.13));
        out.color = mix(out.color, hull.accent.rgb * shade, second * (1.0 - aurora));
        // Rust-brown plating on the Aurora, in clusters.
        let rust_zone = smoothstep(0.46, 0.62, fbm3(q * vec3<f32>(9.0, 14.0, 14.0) + seed));
        let rust = rust_zone * step(0.3, small.id) * aurora;
        out.color = mix(out.color, hull.accent.rgb * mix(0.8, 1.15, small.id), rust);
        // Detail inside busy plates: vents (parallel slots) or raised boxes.
        let busy = step(1.0 - mix(0.35, 0.6, aurora), fract(small.id * 13.7));
        let vertical = small.size.y > small.size.x;
        let along = select(small.local.y, small.local.x, vertical);
        let slot_pitch = size * 0.09;
        let slots = line(abs(fract(along / slot_pitch) - 0.5) * slot_pitch, slot_pitch * 0.18, aa) * step(0.5, fract(small.id * 5.3));
        let inset = step(size * 0.08, small.edge);
        let box_cell = plate(p2 + vec2<f32>(3.1, 7.7), size * 0.45, seed + 9.0);
        let boxes = (1.0 - step(0.5, fract(small.id * 5.3))) * step(0.55, box_cell.id) * line(box_cell.edge, size * 0.025, aa);
        let detail = busy * inset * (slots + boxes * 0.8) * keep(size * 0.05, aa);
        out.color = mix(out.color, out.color * 0.55, clamp(detail, 0.0, 1.0));
        // Far away the detail evens out into a slightly darker, grainier plate.
        out.color *= mix(0.94, 1.0, keep(size * 0.05, aa)) - busy * 0.04 * (1.0 - keep(size * 0.05, aa));
        out.color = mix(out.color, out.color * 0.3, clamp(seams, 0.0, 1.0));
        out.height = -seams + busy * inset * (box_cell.id * 0.6 - slots * 0.8) * keep(size * 0.05, aa) + (big.id - 0.5) * 0.4 * keep(size * 0.02, aa);
        out.rough = clamp(out.rough + (small.id - 0.5) * 0.2 + rust * 0.25, 0.2, 1.0);
        // Windows: rows of small lit rectangles on the sides (fade to an even glow far off).
        if (hull.lights.a > 0.0) {
            out.glow = hull.lights.rgb * window_rows(p2, side, aa, seed, size) * (1.0 - busy * 0.7) * mix(6.0, 2.5, aurora);
        }
    } else if (style == 5) {
        // A textured model: its own texture stays; only lit windows are added.
        if (hull.lights.a > 0.0) {
            out.glow = hull.lights.rgb * window_rows(p2, side, aa, seed, size) * 5.0;
        }
    } else {
        // Asgard: one even dark charcoal, finely etched like hammered metal, with thin
        // engraved lines flowing across it, faint large panels, and tiny white lights.
        let lines = plate(p2, size * 5.0, seed);
        let seams = line(lines.edge, seam_w * 1.2, aa) * 0.7;
        out.color *= mix(0.94, 1.05, lines.id);
        // Hammered, mottled finish (fades to its average far away).
        let fine = keep(size * 0.06, aa);
        let mottle = fbm3(vec3<f32>(p2 / (size * 0.5), seed));
        let speck = noise3(vec3<f32>(p2 / (size * 0.12), seed + 3.0));
        out.color *= mix(0.95, 0.62 + mottle * 0.6 + speck * 0.22, fine);
        // Engraved lines that curve across the hull.
        let warp = p2.y + (fbm3(vec3<f32>(p2 / (size * 6.0), seed + 7.0)) - 0.5) * size * 4.0;
        let spacing = size * 0.55;
        let engraved = line(abs(fract(warp / spacing) - 0.5) * spacing, seam_w * 1.1, aa) * step(0.35, fbm3(vec3<f32>(p2 / (size * 3.0), seed + 1.0)));
        out.color = mix(out.color, out.color * 0.5, clamp(seams + engraved * 0.7, 0.0, 1.0));
        out.height = -seams - engraved * 0.6 + (mottle - 0.5) * 0.3 * fine;
        out.rough = clamp(out.rough + (mottle - 0.5) * 0.3, 0.2, 1.0);
        // Tiny white lights scattered along some of the engraved lines.
        if (hull.lights.a > 0.0) {
            let cell = floor(p2 / (size * 1.1));
            let lit = step(1.0 - hull.lights.a * 0.15, hash21(cell + seed));
            let f = fract(p2 / (size * 1.1)) - 0.5;
            let dot_ = line(length(f) * size * 1.1, size * 0.05, aa);
            let near = keep(size * 0.03, aa);
            out.glow = hull.lights.rgb * mix(lit * 0.002, lit * dot_, near) * 5.0;
        }
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xyz;
    let p = object_position_world_units(in.instance_index, world);
    let q = object_position(in.instance_index, world);
    let n = object_normal(in.instance_index, normalize(in.world_normal));
    let seed = hull.shape.w;
    let aa = length(fwidth(p)) * 0.7 + 1e-4;

    // Triplanar: each face takes the plates of the plane it faces most.
    var wts = pow(abs(n), vec3<f32>(8.0));
    wts = wts / (wts.x + wts.y + wts.z);
    let py = paint(p.xz, q, 0.0, aa, seed + 23.0);
    // Faces looking sideways (+-Z in the ship's frame) carry the windows.
    let pz = paint(p.xy, q, 1.0, aa, seed);
    let px = paint(p.zy, q, 0.0, aa, seed + 37.0);
    let color = px.color * wts.x + py.color * wts.y + pz.color * wts.z;
    let height = px.height * wts.x + py.height * wts.y + pz.height * wts.z;
    let rough = px.rough * wts.x + py.rough * wts.y + pz.rough * wts.z;
    // Window rows (X-303, Aurora) are only on the sides; the Asgard's lights everywhere.
    let glow = px.glow * wts.x + py.glow * wts.y + pz.glow * smoothstep(0.55, 0.9, wts.z);

    // Grime and streaks running along the hull, a little lighter on top.
    let grime = fbm3(q * vec3<f32>(6.0, 10.0, 10.0) + seed);
    let streak = noise3(vec3<f32>(q.x * 3.0, q.y * 60.0, q.z * 60.0) + seed);
    var c = color * mix(0.85, 1.06, grime) * mix(0.95, 1.0, streak);
    c *= mix(0.93, 1.03, smoothstep(-0.5, 0.6, n.y));

    if (i32(hull.shape.y + 0.5) == 5) {
        // Textured model: keep everything from its own material, add the windows' light.
        pbr_input.material.emissive = vec4<f32>(pbr_input.material.emissive.rgb + glow, pbr_input.material.emissive.a);
    } else {
        pbr_input.material.base_color = vec4<f32>(c, 1.0);
        pbr_input.material.perceptual_roughness = clamp(rough + (grime - 0.5) * 0.2, 0.12, 1.0);
        pbr_input.material.metallic = hull.accent.a;
        // Alpha 0: the glow is not dimmed by the camera exposure (Bevy reads it as an exposure weight).
        pbr_input.material.emissive = vec4<f32>(glow, 0.0);
        // Bump from the paint's height, weakened with distance so it never sparkles.
        pbr_input.N = bump_normal(pbr_input.N, world, height, hull.shape.z * keep(hull.shape.x * 0.04, aa));
    }

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
