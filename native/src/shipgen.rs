//! Ships built in code for hulls without an imported model.
//!
//! The Aurora-class Ancient battleship (after stills of the Aurora and the Orion) and the
//! Asgard ship. See each builder for what it is modelled on.
//!
//! Frame as for imported models: +X bow, +Y up, +Z starboard, 1 unit long, centred.

use bevy::prelude::*;
use std::sync::OnceLock;

pub struct ProcShip {
    /// Main hull (light paint).
    pub hull: Mesh,
    /// Bow and stern sections, wing edges (dark paint).
    pub accent: Mesh,
    /// Engine exhausts and lights.
    pub glow: Mesh,
    /// Bounding size (x is 1).
    pub size: [f32; 3],
}

/// The measured shape (top surface, stern) of a ship built here.
pub fn shape(hull: &str) -> Option<crate::models::Shape> {
    let ship = build(hull)?;
    let mut points = Vec::new();
    for m in [&ship.hull, &ship.accent] {
        if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(v)) = m.attribute(Mesh::ATTRIBUTE_POSITION) {
            points.extend_from_slice(v);
        }
    }
    Some(crate::models::Shape::measure(&points, ship.size))
}

pub fn size(hull: &str) -> Option<[f32; 3]> {
    static AURORA: OnceLock<[f32; 3]> = OnceLock::new();
    static ASGARD: OnceLock<[f32; 3]> = OnceLock::new();
    match hull {
        "aurora" => Some(*AURORA.get_or_init(|| aurora().size)),
        "asgard" => Some(*ASGARD.get_or_init(|| asgard().size)),
        _ => None,
    }
}

pub fn build(hull: &str) -> Option<ProcShip> {
    match hull {
        "aurora" => Some(aurora()),
        "asgard" => Some(asgard()),
        _ => None,
    }
}

/// Centres the parts on their joint bounding box and scales them to 1 unit along X.
fn finish(parts: [Mesh; 3]) -> ProcShip {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for m in &parts {
        if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(v)) = m.attribute(Mesh::ATTRIBUTE_POSITION) {
            for p in v {
                lo = lo.min(Vec3::from(*p));
                hi = hi.max(Vec3::from(*p));
            }
        }
    }
    let size = hi - lo;
    let s = 1.0 / size.x;
    let t = Transform::from_scale(Vec3::splat(s)).with_translation(-(lo + hi) / 2.0 * s);
    let [a, b, c] = parts;
    ProcShip { hull: a.transformed_by(t), accent: b.transformed_by(t), glow: c.transformed_by(t), size: (size * s).to_array() }
}

/// The Asgard ship, after the Beliskner-class look (reference: ska-ara's "Asgard
/// Bilskirnir" on Sketchfab, CC BY 4.0, used only as a guide for proportions): a flat,
/// gabled head plate at the bow; a long tapering neck with three round domes; a broad
/// crescent wing sweeping round the stern, its tips forming blades; two tall rounded
/// pillars joined by a curved wall at the back; masts with blue light stacks; blue light
/// strips. Dark grey plating with lighter pillars.
fn asgard() -> ProcShip {
    use crate::meshes::{prism, MeshBuilder};
    let mut hull = MeshBuilder::default();
    let mut light = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let w = [1.0; 4];
    let circle = |cx: f32, cz: f32, r: f32, n: usize| -> Vec<[f32; 2]> {
        (0..n).map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            [cx + a.cos() * r, cz + a.sin() * r]
        }).collect()
    };
    // Arc band around (cx, 0) between radii, centred on the stern direction (-X), +-span.
    let arc = |cx: f32, r0: f32, r1: f32, span: f32, n: usize| -> Vec<[f32; 2]> {
        let mut pts = Vec::new();
        for i in 0..=n {
            let a = std::f32::consts::PI - span + 2.0 * span * i as f32 / n as f32;
            pts.push([cx + a.cos() * r1, a.sin() * r1]);
        }
        for i in (0..=n).rev() {
            let a = std::f32::consts::PI - span + 2.0 * span * i as f32 / n as f32;
            pts.push([cx + a.cos() * r0, a.sin() * r0]);
        }
        pts
    };

    // Head: a flat plate with a gabled front.
    prism(&mut hull, &[[0.494, 0.0], [0.39, 0.26], [0.333, 0.26], [0.333, -0.26], [0.39, -0.26]], -0.022, 0.026, 0.008, w);
    prism(&mut hull, &[[0.47, 0.0], [0.385, 0.2], [0.35, 0.2], [0.35, -0.2], [0.385, -0.2]], 0.026, 0.036, 0.004, w);
    // Neck, wider at the head, with three raised round domes.
    prism(&mut hull, &[[0.34, 0.14], [-0.26, 0.09], [-0.26, -0.09], [0.34, -0.14]], -0.018, 0.02, 0.006, w);
    for x in [0.216, 0.026, -0.164] {
        prism(&mut hull, &circle(x, 0.0, 0.085, 28), 0.02, 0.032, 0.004, w);
        prism(&mut hull, &circle(x, 0.0, 0.055, 24), 0.032, 0.046, 0.004, w);
        prism(&mut light, &circle(x, 0.0, 0.022, 16), 0.046, 0.054, 0.002, w);
    }
    // The crescent wing round the stern, with blade-like tips.
    prism(&mut hull, &arc(0.09, 0.4, 0.59, 61f32.to_radians(), 40), -0.016, 0.016, 0.006, w);
    for side in [1.0f32, -1.0] {
        let tip_a = std::f32::consts::PI - side * 61f32.to_radians();
        let (c, s) = (tip_a.cos(), tip_a.sin());
        let o = [0.09 + c * 0.59, s * 0.59];
        let i = [0.09 + c * 0.4, s * 0.4];
        let tip = [0.09 + c * 0.47 + 0.11, s * 0.47 + side * 0.13];
        let pts = if side > 0.0 { vec![o, tip, i] } else { vec![i, tip, o] };
        prism(&mut hull, &pts, -0.012, 0.012, 0.004, w);
        // Small domes near the tips, masts with light stacks.
        let d = [0.09 + c * 0.5 - 0.02, s * 0.5];
        prism(&mut hull, &circle(d[0], d[1], 0.03, 16), 0.016, 0.04, 0.006, w);
        let m = [-0.12, 0.34 * side];
        prism(&mut hull, &circle(m[0], m[1], 0.009, 8), 0.016, 0.17, 0.002, w);
        for k in 0..3 {
            let y = 0.13 + k as f32 * 0.016;
            prism(&mut glow, &circle(m[0], m[1], 0.016, 10), y, y + 0.008, 0.002, w);
        }
    }
    // Two tall rounded pillars at the stern, joined by a curved wall.
    for side in [1.0f32, -1.0] {
        let z = 0.18 * side;
        let mut pillar = vec![];
        for k in 0..=10 {
            let a = k as f32 / 10.0 * std::f32::consts::PI;
            pillar.push([-0.25 + 0.14 * a.cos(), z + side * 0.028 * a.sin()]);
        }
        for k in 0..=10 {
            let a = std::f32::consts::PI + k as f32 / 10.0 * std::f32::consts::PI;
            pillar.push([-0.25 + 0.14 * a.cos(), z + side * 0.028 * a.sin()]);
        }
        if side < 0.0 {
            pillar.reverse();
        }
        prism(&mut light, &pillar, -0.27, 0.27, 0.01, w);
    }
    prism(&mut light, &arc(-0.25, 0.15, 0.19, 75f32.to_radians(), 24), -0.06, 0.17, 0.008, w);
    // Blue light strips: along the crescent's inner edge and under the neck.
    prism(&mut glow, &arc(0.09, 0.4, 0.412, 40f32.to_radians(), 24), 0.012, 0.02, 0.002, w);
    prism(&mut glow, &[[0.3, 0.02], [-0.24, 0.02], [-0.24, -0.02], [0.3, -0.02]], -0.026, -0.018, 0.002, w);

    finish([hull.build(), light.build(), glow.build()])
}

/// Chamfered block lofted along X through cross-sections (x, half width, half height,
/// centre y, centre z): an octagon with its corners cut by `chamfer` of the smaller half
/// size. Flat-shaded, like the Aurora's slab-sided hull.
fn block(b: &mut crate::meshes::MeshBuilder, stations: &[(f32, f32, f32, f32, f32)], chamfer: f32, color: [f32; 4]) {
    let ring = |&(x, w, h, y, z): &(f32, f32, f32, f32, f32)| -> [Vec3; 8] {
        let c = chamfer * w.min(h);
        [
            Vec3::new(x, y + h, z - w + c),
            Vec3::new(x, y + h, z + w - c),
            Vec3::new(x, y + h - c, z + w),
            Vec3::new(x, y - h + c, z + w),
            Vec3::new(x, y - h, z + w - c),
            Vec3::new(x, y - h, z - w + c),
            Vec3::new(x, y - h + c, z - w),
            Vec3::new(x, y + h - c, z - w),
        ]
    };
    let rings: Vec<[Vec3; 8]> = stations.iter().map(ring).collect();
    for (k, pair) in rings.windows(2).enumerate() {
        let (a, bb) = (&pair[0], &pair[1]);
        let axis_a = Vec3::new(stations[k].0, stations[k].3, stations[k].4);
        for i in 0..8 {
            let j = (i + 1) % 8;
            let out = (a[i] + a[j]) * 0.5 - axis_a;
            let out = Vec3::new(0.0, out.y, out.z);
            b.tri(a[i], a[j], bb[j], Some(out), color);
            b.tri(a[i], bb[j], bb[i], Some(out), color);
        }
    }
    for (r, dir) in [(&rings[0], -Vec3::X), (rings.last().unwrap(), Vec3::X)] {
        for i in 1..7 {
            b.tri(r[0], r[i], r[i + 1], Some(dir), color);
        }
    }
}

/// A simple chamfered box from its centre and half sizes.
fn cube(b: &mut crate::meshes::MeshBuilder, c: Vec3, half: Vec3, chamfer: f32, color: [f32; 4]) {
    block(b, &[(c.x - half.x, half.z, half.y, c.y, c.z), (c.x + half.x, half.z, half.y, c.y, c.z)], chamfer, color);
}

/// A flat convex plate (fin, wing) through `outline`, `thickness` thick.
fn plate(b: &mut crate::meshes::MeshBuilder, outline: &[Vec3], thickness: f32, color: [f32; 4]) {
    let n = (outline[1] - outline[0]).cross(outline[2] - outline[0]).normalize() * thickness * 0.5;
    let top: Vec<Vec3> = outline.iter().map(|p| *p + n).collect();
    let bottom: Vec<Vec3> = outline.iter().map(|p| *p - n).collect();
    let centre = outline.iter().copied().sum::<Vec3>() / outline.len() as f32;
    for i in 1..outline.len() - 1 {
        b.tri(top[0], top[i], top[i + 1], Some(n), color);
        b.tri(bottom[0], bottom[i], bottom[i + 1], Some(-n), color);
    }
    for i in 0..outline.len() {
        let j = (i + 1) % outline.len();
        let out = (outline[i] + outline[j]) * 0.5 - centre;
        b.tri(top[i], top[j], bottom[j], Some(out), color);
        b.tri(top[i], bottom[j], bottom[i], Some(out), color);
    }
}

/// Small deterministic random numbers for the greebles.
fn rnd(i: u32, salt: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

/// The Aurora-class battleship, after stills and a top-down render of the Aurora and the
/// Orion: a long slab-sided hull about an eighth as wide as it is long, built up in
/// stepped decks with a wider raised block amidships and one long pod low on the
/// starboard side; a blunt, faceted head at the bow with a rust-brown plate under it; small
/// swept fins a quarter of the way along; at the stern, big fins angled up and out in a V
/// with rust-brown inner faces; thin spikes and antennas all over the decks and flanks; and
/// warm white rectangular engines at the stern. Dark gunmetal patched with rust (painted
/// by the hull shader).
fn aurora() -> ProcShip {
    use crate::meshes::MeshBuilder;
    let mut hull = MeshBuilder::default();
    let mut accent = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let w = [1.0; 4];

    // The hull, tapering to a blunt bow.
    block(&mut hull, &[(-0.5, 0.058, 0.05, 0.0, 0.0), (-0.32, 0.068, 0.058, 0.0, 0.0), (-0.1, 0.066, 0.06, 0.0, 0.0), (0.3, 0.064, 0.056, 0.0, 0.0), (0.42, 0.058, 0.054, 0.0, 0.0)], 0.3, w);
    // The faceted head.
    block(&mut hull, &[(0.4, 0.064, 0.064, 0.006, 0.0), (0.455, 0.066, 0.066, 0.006, 0.0), (0.485, 0.05, 0.052, 0.0, 0.0), (0.5, 0.028, 0.03, -0.004, 0.0)], 0.48, w);
    block(&mut accent, &[(0.38, 0.048, 0.012, -0.07, 0.0), (0.47, 0.04, 0.01, -0.066, 0.0)], 0.3, w);
    cube(&mut hull, Vec3::new(0.43, 0.075, 0.0), Vec3::new(0.035, 0.01, 0.04), 0.45, w);
    for k in 0..5 {
        cube(&mut glow, Vec3::new(0.466, 0.077, -0.028 + k as f32 * 0.014), Vec3::new(0.0015, 0.003, 0.004), 0.0, w);
    }
    // Stepped decks; the wider raised block amidships.
    cube(&mut hull, Vec3::new(0.0, 0.066, 0.0), Vec3::new(0.32, 0.01, 0.05), 0.35, w);
    cube(&mut hull, Vec3::new(-0.06, 0.083, -0.004), Vec3::new(0.17, 0.008, 0.036), 0.35, w);
    cube(&mut hull, Vec3::new(0.011, 0.0, 0.0), Vec3::new(0.1, 0.07, 0.084), 0.32, w);
    cube(&mut hull, Vec3::new(0.011, 0.075, 0.0), Vec3::new(0.085, 0.008, 0.07), 0.4, w);
    cube(&mut hull, Vec3::new(0.24, 0.077, 0.0), Vec3::new(0.05, 0.012, 0.03), 0.35, w);
    // The starboard pod and a smaller bulge to port.
    block(&mut hull, &[(-0.09, 0.004, 0.004, -0.02, 0.118), (-0.07, 0.034, 0.03, -0.02, 0.118), (0.23, 0.034, 0.03, -0.02, 0.118), (0.26, 0.004, 0.004, -0.02, 0.118)], 0.4, w);
    cube(&mut accent, Vec3::new(0.08, -0.02, 0.153), Vec3::new(0.12, 0.012, 0.002), 0.2, w);
    cube(&mut hull, Vec3::new(0.23, 0.01, -0.074), Vec3::new(0.06, 0.03, 0.012), 0.35, w);
    // Keel.
    cube(&mut hull, Vec3::new(-0.02, -0.066, 0.0), Vec3::new(0.3, 0.01, 0.042), 0.35, w);
    // Flanks: blocks of different sizes, some rust-brown, with drone ports between.
    for side in [1.0f32, -1.0] {
        let mut x = -0.32;
        let mut k = if side > 0.0 { 0u32 } else { 50 };
        while x < 0.38 {
            let len = 0.025 + rnd(k, 7) * 0.045;
            let in_pod = side > 0.0 && x > -0.1 && x < 0.27;
            let out = 0.005 + rnd(k, 8) * 0.01;
            let yc = -0.03 + rnd(k, 9) * 0.06;
            let hh = 0.01 + rnd(k, 10) * 0.016;
            if !in_pod && !(x > -0.1 && x < 0.12) {
                let target = if rnd(k, 11) < 0.3 { &mut accent } else { &mut hull };
                cube(target, Vec3::new(x + len * 0.5, yc, side * (0.066 + out * 0.5)), Vec3::new(len * 0.45, hh, out * 0.5 + 0.003), 0.35, w);
            }
            x += len + 0.004 + rnd(k, 13) * 0.008;
            k += 1;
        }
    }
    // Spikes and antennas on the decks and flanks.
    for k in 0..36u32 {
        let x = -0.34 + rnd(k, 61) * 0.74;
        let top = rnd(k, 62) < 0.6;
        let len = 0.012 + rnd(k, 63) * 0.03;
        if top {
            let z = (rnd(k, 64) - 0.5) * 0.1;
            cube(&mut hull, Vec3::new(x, 0.078 + len * 0.5, z), Vec3::new(0.0012, len * 0.5, 0.0012), 0.0, w);
        } else {
            let side = if rnd(k, 65) < 0.5 { 1.0 } else { -1.0 };
            let y = (rnd(k, 66) - 0.5) * 0.08;
            cube(&mut hull, Vec3::new(x, y, side * (0.072 + len * 0.5)), Vec3::new(0.0012, 0.0012, len * 0.5), 0.0, w);
        }
    }
    // Small swept fins a quarter of the way along, above and below.
    for (y, z) in [(0.05f32, 1.0f32), (0.05, -1.0), (-0.04, 1.0), (-0.04, -1.0)] {
        plate(&mut accent, &[Vec3::new(-0.16, y, z * 0.066), Vec3::new(-0.2, y + y.signum() * 0.02, z * 0.1), Vec3::new(-0.225, y + y.signum() * 0.02, z * 0.1), Vec3::new(-0.21, y, z * 0.066)], 0.006, w);
    }
    // The stern: big fins in a V, up and out, rust on their inner faces, an armoured block
    // and engines along their trailing edges.
    for side in [1.0f32, -1.0] {
        let root = [Vec3::new(-0.33, 0.05, side * 0.04), Vec3::new(-0.46, 0.05, side * 0.04)];
        let tip = [Vec3::new(-0.39, 0.16, side * 0.15), Vec3::new(-0.49, 0.16, side * 0.15)];
        let outline = [root[0], tip[0], tip[1], root[1]];
        plate(&mut hull, &outline, 0.026, w);
        let inset = |p: Vec3| p + Vec3::new(0.0, 0.0, -side * 0.0135);
        let c = (root[0] + tip[0] + tip[1] + root[1]) / 4.0;
        let shrink = |p: Vec3| c + (p - c) * 0.78;
        plate(&mut accent, &outline.iter().map(|p| inset(shrink(*p))).collect::<Vec<_>>(), 0.004, w);
        cube(&mut hull, Vec3::new(-0.44, 0.165, side * 0.155), Vec3::new(0.05, 0.012, 0.018), 0.35, w);
        for t in 0..3 {
            let f = 0.2 + t as f32 * 0.28;
            let p = root[1] + (tip[1] - root[1]) * f;
            cube(&mut glow, Vec3::new(p.x - 0.006, p.y, p.z), Vec3::new(0.002, 0.012, 0.014), 0.2, w);
        }
        // Lower fins, smaller.
        plate(&mut hull, &[Vec3::new(-0.36, -0.045, side * 0.04), Vec3::new(-0.42, -0.1, side * 0.1), Vec3::new(-0.48, -0.1, side * 0.1), Vec3::new(-0.47, -0.045, side * 0.04)], 0.018, w);
    }
    // Main engines in the stern face.
    for z in [-0.028f32, 0.028] {
        cube(&mut glow, Vec3::new(-0.501, 0.02, z), Vec3::new(0.002, 0.018, 0.02), 0.2, w);
        cube(&mut glow, Vec3::new(-0.501, -0.022, z), Vec3::new(0.002, 0.01, 0.012), 0.2, w);
    }

    finish([hull.build(), accent.build(), glow.build()])
}
