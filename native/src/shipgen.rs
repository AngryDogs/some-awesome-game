//! Ships built in code for hulls without an imported model.
//!
//! The Aurora-class Ancient battleship, after its on-screen look as described by the
//! Stargate wikis: long and slender (several times longer than wide), sleek and symmetrical
//! from afar but "chunky" up close, with turrets, reinforcements and windows on the
//! hull; light brown with dark brown sections at the bow and stern; armed with drones.
//! Built here as a lofted blade-like hull with a broad flattened bow, tiered dorsal
//! superstructure, a ventral keel, swept rear wings with engine pods and drone turrets.
//!
//! Frame as for imported models: +X bow, +Y up, +Z starboard, 1 unit long, centred.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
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

#[derive(Default)]
struct Builder {
    pos: Vec<[f32; 3]>,
    idx: Vec<u32>,
}

impl Builder {
    /// A tube through cross-sections (x, half width, half height, centre y), with a rounded-
    /// rectangle ("superellipse") profile, closed at both ends.
    fn loft(&mut self, stations: &[(f32, f32, f32, f32)], z: f32, around: usize, power: f32) {
        let base = self.pos.len() as u32;
        for &(x, w, h, y) in stations {
            for i in 0..around {
                let a = i as f32 / around as f32 * std::f32::consts::TAU;
                let (s, c) = a.sin_cos();
                let sx = c.signum() * c.abs().powf(2.0 / power);
                let sy = s.signum() * s.abs().powf(2.0 / power);
                self.pos.push([x, y + sy * h, z + sx * w]);
            }
        }
        let n = stations.len() as u32;
        let r = around as u32;
        for j in 0..n - 1 {
            for i in 0..r {
                let a = base + j * r + i;
                let b = base + j * r + (i + 1) % r;
                let c = a + r;
                let d = b + r;
                self.idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        // End caps (fans around the centre of each end).
        for (j, flip) in [(0u32, true), (n - 1, false)] {
            let (x, _, _, y) = stations[j as usize];
            let centre = self.pos.len() as u32;
            self.pos.push([x, y, z]);
            for i in 0..r {
                let a = base + j * r + i;
                let b = base + j * r + (i + 1) % r;
                if flip {
                    self.idx.extend_from_slice(&[centre, a, b]);
                } else {
                    self.idx.extend_from_slice(&[centre, b, a]);
                }
            }
        }
    }

    /// A box, for turrets and fittings.
    fn cuboid(&mut self, c: Vec3, half: Vec3) {
        let stations = [(c.x - half.x, half.z, half.y, c.y), (c.x + half.x, half.z, half.y, c.y)];
        self.loft(&stations, c.z, 4 * 2, 8.0);
    }

    fn mirrored(&mut self, f: impl Fn(&mut Builder, f32)) {
        f(self, 1.0);
        f(self, -1.0);
    }

    fn build(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_indices(Indices::U32(self.idx));
        mesh.compute_smooth_normals();
        mesh
    }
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

fn aurora() -> ProcShip {
    let mut hull = Builder::default();
    let mut accent = Builder::default();
    let mut glow = Builder::default();
    let p = 3.2; // squarish, slab-sided sections

    // Main hull in three parts so the bow and stern can be painted darker.
    // Stern block.
    accent.loft(&[(-0.5, 0.05, 0.045, 0.0), (-0.47, 0.068, 0.062, 0.0), (-0.4, 0.08, 0.075, 0.0)], 0.0, 28, p);
    // Midships: widest at the rear third, narrowing toward the neck.
    hull.loft(
        &[(-0.4, 0.08, 0.075, 0.0), (-0.3, 0.085, 0.078, 0.0), (-0.15, 0.078, 0.07, 0.0), (0.0, 0.066, 0.058, 0.0), (0.14, 0.055, 0.045, 0.0), (0.24, 0.058, 0.036, 0.0)],
        0.0,
        28,
        p,
    );
    // Bow: flares into a broad, flat head, then narrows to a blunt blade tip.
    accent.loft(&[(0.24, 0.058, 0.036, 0.0), (0.31, 0.078, 0.03, 0.0), (0.39, 0.082, 0.026, 0.0), (0.45, 0.06, 0.02, 0.0), (0.49, 0.025, 0.012, 0.0), (0.5, 0.008, 0.006, 0.0)], 0.0, 28, p);

    // Tiered dorsal superstructure.
    hull.loft(&[(-0.38, 0.01, 0.01, 0.07), (-0.34, 0.04, 0.035, 0.085), (-0.05, 0.036, 0.032, 0.075), (0.08, 0.02, 0.02, 0.06), (0.12, 0.004, 0.004, 0.05)], 0.0, 20, p);
    hull.loft(&[(-0.32, 0.006, 0.006, 0.11), (-0.29, 0.022, 0.02, 0.12), (-0.12, 0.02, 0.018, 0.115), (-0.06, 0.004, 0.004, 0.105)], 0.0, 16, p);
    // Bridge tower.
    hull.cuboid(Vec3::new(-0.2, 0.15, 0.0), Vec3::new(0.035, 0.014, 0.014));
    // Ventral keel.
    hull.loft(&[(-0.44, 0.01, 0.01, -0.07), (-0.4, 0.03, 0.035, -0.085), (-0.05, 0.026, 0.03, -0.075), (0.06, 0.004, 0.006, -0.06)], 0.0, 20, p);

    // Swept rear wings with engine pods at their tips.
    hull.mirrored(|b, side| {
        let stations = [(-0.2, 0.004, 0.006, -0.01), (-0.26, 0.03, 0.012, -0.015), (-0.4, 0.04, 0.012, -0.03), (-0.46, 0.02, 0.01, -0.035)];
        // A wing is a flattened loft angled outward: build it along x, then shear in z.
        let start = b.pos.len();
        let istart = b.idx.len();
        b.loft(&stations, 0.0, 12, 2.0);
        for v in &mut b.pos[start..] {
            let t = ((-0.2 - v[0]) / 0.26).clamp(0.0, 1.0);
            v[2] = (0.07 + t * 0.1 + v[2]) * side;
        }
        // Mirroring turns the triangles inside out; flip them back.
        if side < 0.0 {
            for tri in b.idx[istart..].chunks_mut(3) {
                tri.swap(1, 2);
            }
        }
    });
    accent.mirrored(|b, side| {
        b.loft(&[(-0.52, 0.012, 0.012, -0.035), (-0.5, 0.022, 0.022, -0.035), (-0.38, 0.022, 0.022, -0.035), (-0.33, 0.01, 0.01, -0.035)], 0.17 * side, 16, 2.0);
    });
    // Drone turrets along the dorsal shoulders, reinforcement ribs on the flanks.
    hull.mirrored(|b, side| {
        for k in 0..6 {
            let x = -0.3 + k as f32 * 0.07;
            b.cuboid(Vec3::new(x, 0.06, 0.055 * side), Vec3::new(0.012, 0.01, 0.01));
        }
        for k in 0..9 {
            let x = -0.36 + k as f32 * 0.07;
            b.cuboid(Vec3::new(x, 0.0, 0.07 * side + 0.012 * side), Vec3::new(0.004, 0.05, 0.006));
        }
    });

    // Engine exhausts: three on the stern, one per pod; a lit band along the bow.
    for (y, z) in [(0.0, 0.0), (0.0, 0.035), (0.0, -0.035)] {
        glow.loft(&[(-0.506, 0.014, 0.014, y), (-0.5, 0.017, 0.017, y)], z, 16, 2.0);
    }
    glow.mirrored(|b, side| b.loft(&[(-0.526, 0.014, 0.014, -0.035), (-0.518, 0.017, 0.017, -0.035)], 0.17 * side, 16, 2.0));
    glow.mirrored(|b, side| b.cuboid(Vec3::new(0.36, 0.0, 0.08 * side), Vec3::new(0.05, 0.004, 0.003)));

    finish([hull.build(), accent.build(), glow.build()])
}
