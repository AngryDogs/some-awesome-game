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

/// The Aurora-class battleship, after stills of the Aurora and the Orion: a long, boxy,
/// slab-sided hull built up in stepped decks and crowded with blocks and fittings; a blunt
/// octagonal head at the bow with the bridge on top and a rust-brown plate beneath; a long
/// sensor ridge on the dorsal deck; drone launchers along the flanks; and at the stern a
/// tall block with swept tail wings, a dorsal fin, and warm white rectangular engines along
/// the wings' trailing edges. Dark gunmetal with rust-brown plating (painted by the hull
/// shader).
fn aurora() -> ProcShip {
    use crate::meshes::MeshBuilder;
    let mut hull = MeshBuilder::default();
    let mut accent = MeshBuilder::default();
    let mut glow = MeshBuilder::default();
    let w = [1.0; 4];

    // Main hull: stern block, long body, blunt octagonal head.
    block(&mut hull, &[(-0.5, 0.058, 0.052, 0.01, 0.0), (-0.44, 0.078, 0.066, 0.01, 0.0), (-0.36, 0.076, 0.06, 0.0, 0.0)], 0.35, w);
    block(&mut hull, &[(-0.36, 0.074, 0.058, 0.0, 0.0), (-0.1, 0.072, 0.056, 0.0, 0.0), (0.2, 0.066, 0.051, 0.0, 0.0), (0.33, 0.068, 0.054, 0.0, 0.0)], 0.3, w);
    block(&mut hull, &[(0.33, 0.084, 0.066, 0.004, 0.0), (0.44, 0.088, 0.07, 0.004, 0.0), (0.478, 0.076, 0.06, 0.0, 0.0), (0.5, 0.05, 0.042, -0.004, 0.0)], 0.42, w);
    // Rust-brown plate under the head, and the bridge on top of it.
    block(&mut accent, &[(0.37, 0.06, 0.012, -0.072, 0.0), (0.47, 0.05, 0.01, -0.068, 0.0)], 0.3, w);
    cube(&mut hull, Vec3::new(0.405, 0.077, 0.0), Vec3::new(0.04, 0.012, 0.05), 0.4, w);
    cube(&mut hull, Vec3::new(0.415, 0.092, 0.0), Vec3::new(0.022, 0.006, 0.028), 0.4, w);
    for k in 0..6 {
        let z = -0.04 + k as f32 * 0.016;
        cube(&mut glow, Vec3::new(0.4455, 0.084, z), Vec3::new(0.002, 0.003, 0.005), 0.0, w);
    }

    // Stepped dorsal decks and the long sensor ridge.
    cube(&mut hull, Vec3::new(-0.02, 0.064, 0.0), Vec3::new(0.3, 0.012, 0.052), 0.35, w);
    cube(&mut hull, Vec3::new(-0.08, 0.083, -0.006), Vec3::new(0.18, 0.009, 0.034), 0.35, w);
    cube(&mut hull, Vec3::new(0.13, 0.083, 0.04), Vec3::new(0.17, 0.008, 0.011), 0.4, w);
    cube(&mut hull, Vec3::new(0.13, 0.093, 0.04), Vec3::new(0.15, 0.003, 0.006), 0.4, w);
    // Deck fittings: raised boxes, a dome, short masts.
    for k in 0..14u32 {
        let x = -0.3 + rnd(k, 1) * 0.55;
        let z = (rnd(k, 2) - 0.5) * 0.08;
        let h = 0.004 + rnd(k, 3) * 0.008;
        cube(&mut hull, Vec3::new(x, 0.078 + h, z), Vec3::new(0.008 + rnd(k, 4) * 0.018, h, 0.006 + rnd(k, 5) * 0.01), 0.3, w);
    }
    block(&mut hull, &[(-0.03, 0.001, 0.001, 0.092, -0.02), (-0.015, 0.012, 0.01, 0.094, -0.02), (0.0, 0.012, 0.01, 0.094, -0.02), (0.015, 0.001, 0.001, 0.092, -0.02)], 0.5, w);
    for (x, z, h) in [(-0.22, 0.03, 0.05), (-0.2, 0.036, 0.038), (-0.18, 0.03, 0.03)] {
        cube(&mut hull, Vec3::new(x, 0.092 + h * 0.5, z), Vec3::new(0.0015, h * 0.5, 0.0015), 0.0, w);
    }

    // Flanks: rows of blocks of different sizes, some in rust-brown plating, with the drone
    // launchers (dark slots) between them.
    for side in [1.0f32, -1.0] {
        let mut x = -0.34;
        let mut k = if side > 0.0 { 0u32 } else { 50 };
        while x < 0.3 {
            let len = 0.03 + rnd(k, 7) * 0.05;
            let out = 0.006 + rnd(k, 8) * 0.012;
            let yc = -0.03 + rnd(k, 9) * 0.05;
            let hh = 0.012 + rnd(k, 10) * 0.018;
            let target = if rnd(k, 11) < 0.22 { &mut accent } else { &mut hull };
            cube(target, Vec3::new(x + len * 0.5, yc, side * (0.07 + out * 0.5)), Vec3::new(len * 0.45, hh, out * 0.5 + 0.004), 0.35, w);
            if rnd(k, 12) < 0.5 {
                // Drone launch tubes: a short row of dark round-ish ports.
                for t in 0..3 {
                    let tx = x + 0.008 + t as f32 * 0.009;
                    cube(&mut accent, Vec3::new(tx, -0.042, side * 0.0745), Vec3::new(0.0035, 0.0035, 0.002), 0.5, w);
                }
            }
            x += len + 0.004 + rnd(k, 13) * 0.01;
            k += 1;
        }
    }
    // Belly: a long keel with blocks.
    cube(&mut hull, Vec3::new(-0.04, -0.064, 0.0), Vec3::new(0.29, 0.01, 0.045), 0.35, w);
    for k in 0..10u32 {
        let x = -0.3 + rnd(k, 21) * 0.55;
        let z = (rnd(k, 22) - 0.5) * 0.07;
        cube(&mut hull, Vec3::new(x, -0.076, z), Vec3::new(0.01 + rnd(k, 23) * 0.02, 0.005, 0.006 + rnd(k, 24) * 0.01), 0.3, w);
    }

    // Stern: swept tail wings angled up and out, a tall dorsal fin, a small ventral fin.
    let dihedral = 0.32f32;
    for side in [1.0f32, -1.0] {
        let root_y = 0.02;
        let tip_z = 0.2;
        let tip_y = root_y + (tip_z - 0.07) * dihedral;
        let outline = [
            Vec3::new(-0.36, root_y, side * 0.07),
            Vec3::new(-0.45, tip_y, side * tip_z),
            Vec3::new(-0.53, tip_y, side * tip_z),
            Vec3::new(-0.49, root_y, side * 0.07),
        ];
        plate(&mut hull, &outline, 0.022, w);
        // Rust-brown inner panel on top of the wing.
        let inner: Vec<Vec3> = outline.iter().map(|p| Vec3::new(p.x, p.y, p.z) + Vec3::new(0.0, 0.012, 0.0)).collect();
        let shrink = |p: Vec3| inner.iter().copied().sum::<Vec3>() / 4.0 + (p - inner.iter().copied().sum::<Vec3>() / 4.0) * 0.72;
        plate(&mut accent, &inner.iter().map(|p| shrink(*p)).collect::<Vec<_>>(), 0.004, w);
        // An armoured block at the wing tip.
        cube(&mut hull, Vec3::new(-0.49, tip_y, side * tip_z), Vec3::new(0.045, 0.016, 0.012), 0.35, w);
        // Engines: rectangles glowing along the trailing edge and in the tip block.
        for t in 0..3 {
            let f = 0.2 + t as f32 * 0.28;
            let a = Vec3::new(-0.49, root_y, side * 0.07);
            let b = Vec3::new(-0.53, tip_y, side * tip_z);
            let c = a + (b - a) * f;
            cube(&mut glow, Vec3::new(c.x - 0.009, c.y, c.z), Vec3::new(0.002, 0.008, 0.018), 0.2, w);
        }
        cube(&mut glow, Vec3::new(-0.536, tip_y, side * tip_z), Vec3::new(0.002, 0.011, 0.008), 0.2, w);
    }
    plate(&mut hull, &[Vec3::new(-0.36, 0.06, 0.0), Vec3::new(-0.44, 0.175, 0.0), Vec3::new(-0.48, 0.175, 0.0), Vec3::new(-0.48, 0.06, 0.0)], 0.012, w);
    plate(&mut accent, &[Vec3::new(-0.4, 0.075, 0.0), Vec3::new(-0.445, 0.155, 0.0), Vec3::new(-0.47, 0.155, 0.0), Vec3::new(-0.47, 0.075, 0.0)], 0.016, w);
    plate(&mut hull, &[Vec3::new(-0.38, -0.05, 0.0), Vec3::new(-0.45, -0.105, 0.0), Vec3::new(-0.48, -0.105, 0.0), Vec3::new(-0.47, -0.05, 0.0)], 0.01, w);
    // Main engines in the stern block: two big rectangles and two small ones.
    for z in [-0.026f32, 0.026] {
        cube(&mut glow, Vec3::new(-0.501, 0.022, z), Vec3::new(0.002, 0.018, 0.02), 0.2, w);
        cube(&mut glow, Vec3::new(-0.501, -0.022, z), Vec3::new(0.002, 0.01, 0.012), 0.2, w);
    }

    finish([hull.build(), accent.build(), glow.build()])
}
