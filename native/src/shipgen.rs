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

/// The Asgard O'Neill-class warship: an arrowhead silhouette, sleeker than the older
/// hammerhead Beliskner class. A broad, flat arrowhead forward section; a raised central
/// hull running back from it with a dorsal ridge; two heavy legs swept down and out at the
/// rear; smooth grey Asgard plating with blue lights.
fn asgard() -> ProcShip {
    let mut hull = Builder::default();
    let mut head = crate::meshes::MeshBuilder::default();
    let mut glow = Builder::default();
    let p = 2.6;

    // Arrowhead: tip forward, wide swept corners, a notch at the back where the hull joins.
    let arrow: Vec<[f32; 2]> = vec![
        [0.5, 0.0], [0.3, 0.07], [0.08, 0.2], [-0.06, 0.34], [-0.12, 0.33], [-0.06, 0.18], [-0.02, 0.08],
        [-0.02, -0.08], [-0.06, -0.18], [-0.12, -0.33], [-0.06, -0.34], [0.08, -0.2], [0.3, -0.07],
    ];
    crate::meshes::prism(&mut head, &arrow, -0.018, 0.022, 0.012, [1.0; 4]);
    // A second, smaller raised plate on top of the arrowhead.
    let plate: Vec<[f32; 2]> = arrow.iter().map(|q| [q[0] * 0.72 + 0.06, q[1] * 0.6]).collect();
    crate::meshes::prism(&mut head, &plate, 0.022, 0.04, 0.008, [1.0; 4]);

    // Central hull: from under the arrowhead back to the stern, deepest at the rear.
    hull.loft(
        &[(0.2, 0.01, 0.01, 0.0), (0.14, 0.05, 0.04, 0.005), (0.0, 0.085, 0.07, -0.01), (-0.2, 0.095, 0.085, -0.02), (-0.4, 0.085, 0.08, -0.025), (-0.5, 0.05, 0.05, -0.02)],
        0.0,
        28,
        p,
    );
    // Dorsal ridge and bridge.
    hull.loft(&[(0.1, 0.005, 0.005, 0.05), (0.04, 0.03, 0.03, 0.075), (-0.3, 0.035, 0.035, 0.09), (-0.44, 0.01, 0.01, 0.07)], 0.0, 20, p);
    hull.cuboid(Vec3::new(-0.05, 0.11, 0.0), Vec3::new(0.04, 0.012, 0.02));
    // Rear legs, swept down and out.
    hull.mirrored(|b, side| {
        let start = b.pos.len();
        let istart = b.idx.len();
        b.loft(&[(-0.18, 0.01, 0.01, -0.04), (-0.24, 0.035, 0.03, -0.05), (-0.4, 0.03, 0.025, -0.1), (-0.5, 0.015, 0.012, -0.14)], 0.0, 14, 2.2);
        for v in &mut b.pos[start..] {
            let t = ((-0.18 - v[0]) / 0.32).clamp(0.0, 1.0);
            v[2] = (0.06 + t * 0.16 + v[2]) * side;
        }
        if side < 0.0 {
            for tri in b.idx[istart..].chunks_mut(3) {
                tri.swap(1, 2);
            }
        }
    });
    // Engines and lights: two drive glows at the stern, light strips along the arrowhead.
    for z in [0.035, -0.035] {
        glow.loft(&[(-0.506, 0.016, 0.016, -0.02), (-0.5, 0.02, 0.02, -0.02)], z, 16, 2.0);
    }
    glow.mirrored(|b, side| {
        for k in 0..5 {
            let x = 0.28 - k as f32 * 0.07;
            let z = (0.08 + k as f32 * 0.045) * side;
            b.cuboid(Vec3::new(x, 0.024, z), Vec3::new(0.018, 0.003, 0.004));
        }
    });
    finish([hull.build(), head.build(), glow.build()])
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
