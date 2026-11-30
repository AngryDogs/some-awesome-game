//! Imported 3D models from Sketchfab (see assets/models/CREDITS.txt). They are embedded in
//! the executable and served to Bevy's glTF loader from memory as `models://<name>.glb`.
//! tools/models/prepare-models.mjs has already turned each one into the ship frame (+X bow,
//! +Y up), centred it and scaled it to 1 unit along X.

use crate::data::{rgb, HullDef};
use crate::visuals::{glow_material, ChevronLamp, GateSpin};
use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::AssetSourceBuilder;
use bevy::gltf::{GltfAssetLabel, GltfMaterialName};
use bevy::prelude::*;
use bevy::render::primitives::Aabb;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

macro_rules! model {
    ($name:literal) => {
        ($name, include_bytes!(concat!("../assets/models/", $name, ".glb")) as &'static [u8])
    };
}

const FILES: [(&str, &[u8]); 9] = [
    model!("x302"),
    model!("glider"),
    model!("jumper"),
    model!("x303"),
    model!("alkesh"),
    model!("x304"),
    model!("hatak"),
    model!("gate"),
    model!("atlantis"),
];

#[derive(Deserialize, Clone, Debug)]
#[allow(dead_code)]
pub struct ModelInfo {
    /// Size after preparation: X is always 1.
    pub size: [f32; 3],
    /// Distance of the nearest vertex from the model's Z axis (the gate's opening).
    pub inner_radius: f32,
    pub title: String,
    pub author: String,
    pub license: String,
    /// Top-surface height over a GRID x GRID grid (x along the length, z across).
    #[serde(default)]
    pub top: Vec<Option<f32>>,
    /// Stern profile: for each slice across, the rearmost point (x, height).
    #[serde(default)]
    #[allow(dead_code)]
    pub rear: Vec<Option<[f32; 2]>>,
}

pub const GRID: usize = 24;

/// A model's measured shape (1 unit long, centred): size, top surface, stern profile.
pub struct Shape {
    pub size: [f32; 3],
    pub top: Vec<Option<f32>>,
    #[allow(dead_code)]
    pub rear: Vec<Option<[f32; 2]>>,
}

impl Shape {
    /// Measures a shape from vertex positions (for ships built in code).
    pub fn measure(points: &[[f32; 3]], size: [f32; 3]) -> Shape {
        let mut top = vec![None; GRID * GRID];
        let mut rear: Vec<Option<[f32; 2]>> = vec![None; GRID];
        let cell = |v: f32, s: f32| (((v / s + 0.5) * GRID as f32).floor() as i32).clamp(0, GRID as i32 - 1) as usize;
        for p in points {
            let k = cell(p[0], size[0]) * GRID + cell(p[2], size[2]);
            top[k] = Some(top[k].map_or(p[1], |t: f32| t.max(p[1])));
            let r = cell(p[2], size[2]);
            if rear[r].is_none_or(|q| p[0] < q[0]) {
                rear[r] = Some([p[0], p[1]]);
            }
        }
        Shape { size, top, rear }
    }

    /// Top height near normalised (x, z), snapping to the nearest part of the hull if that
    /// spot is off the model. Returns (x, height, z) on the hull.
    pub fn on_top(&self, x: f32, z: f32) -> Vec3 {
        let cx = |i: usize| (i as f32 + 0.5) / GRID as f32 - 0.5;
        let mut best = (f32::MAX, Vec3::new(x, 0.0, z));
        for i in 0..GRID {
            for j in 0..GRID {
                let Some(h) = self.top[i * GRID + j] else { continue };
                let (px, pz) = (cx(i) * self.size[0], cx(j) * self.size[2]);
                let d = (px - x).powi(2) + (pz - z).powi(2);
                // Prefer the spot itself; otherwise the nearest covered cell.
                let inside = (px - x).abs() <= self.size[0] / GRID as f32 * 0.5 && (pz - z).abs() <= self.size[2] / GRID as f32 * 0.5;
                if inside {
                    return Vec3::new(x, h, z);
                }
                if d < best.0 {
                    best = (d, Vec3::new(px, h, pz));
                }
            }
        }
        best.1
    }

}

pub fn shape(hull: &str) -> Option<&'static Shape> {
    static SHAPES: OnceLock<HashMap<String, Shape>> = OnceLock::new();
    SHAPES
        .get_or_init(|| {
            let mut out: HashMap<String, Shape> = manifest()
                .iter()
                .filter(|(_, m)| m.top.len() == GRID * GRID)
                .map(|(k, m)| (k.clone(), Shape { size: m.size, top: m.top.clone(), rear: m.rear.clone() }))
                .collect();
            for h in &crate::data::data().hulls {
                if let Some(s) = crate::shipgen::shape(&h.id) {
                    out.insert(h.id.clone(), s);
                }
            }
            out
        })
        .get(hull)
}

/// Where a module sits on the hull, in the ship frame: on the model's top surface (snapped
/// onto the hull if its mount falls beside the model), or on the line-art hull's deck.
pub fn mount_position(hull: &HullDef, slot: &crate::data::Slot) -> Vec3 {
    match shape(&hull.id).zip(ship_transform(hull)) {
        Some((sh, t)) => {
            let s = t.scale.x;
            let p = sh.on_top((slot.x - t.translation.x) / s, (slot.y - t.translation.z) / s);
            Vec3::new(t.translation.x + p.x * s, p.y * s, t.translation.z + p.z * s)
        }
        None => Vec3::new(slot.x, (hull.radius * 0.2).max(2.5) * 0.5, slot.y),
    }
}

/// Engine exhaust points (ship frame) and sizes: the hull's engines, moved onto the model's
/// stern.
/// Engines that sit in real nozzles on the model, as (centre, radius) in the model's
/// normalised frame, measured from each model's stern. Only these get exhaust plumes: ships
/// without visible engines (Ha'tak, Asgard, Aurora) have none.
/// The BC-304 has two big round engines under the main hull's stern, two small ones beside
/// them, and two on the back of each hangar pod.
fn model_nozzles(hull: &str) -> &'static [([f32; 3], f32)] {
    match hull {
        // SL-3: two big engines at the stern and a smaller one at the back of each nacelle.
        "x302" => &[([-0.499, -0.004, 0.069], 0.04), ([-0.499, -0.004, -0.069], 0.04), ([-0.388, -0.012, 0.187], 0.027), ([-0.388, -0.012, -0.187], 0.027)],
        // Pathos: an engine at the back of each pod.
        "glider" => &[([-0.463, 0.005, 0.29], 0.05), ([-0.463, 0.005, -0.29], 0.05)],
        // X-303: two big engines low at the stern and a row of small ones above them.
        "x303" => &[
            ([-0.488, -0.135, 0.069], 0.042),
            ([-0.488, -0.135, -0.069], 0.042),
            ([-0.478, -0.012, 0.024], 0.013),
            ([-0.478, -0.012, -0.024], 0.013),
            ([-0.478, -0.012, 0.072], 0.013),
            ([-0.478, -0.012, -0.072], 0.013),
            ([-0.478, -0.012, 0.12], 0.013),
            ([-0.478, -0.012, -0.12], 0.013),
        ],
        // Meera: a slit ion drive across the stern, as a row of small plumes.
        "jumper" => &[
            ([-0.5, -0.018, 0.0], 0.012),
            ([-0.5, -0.018, 0.055], 0.012),
            ([-0.5, -0.018, -0.055], 0.012),
            ([-0.5, -0.018, 0.11], 0.012),
            ([-0.5, -0.018, -0.11], 0.012),
        ],
        // Al'kesh: two engines at the back of the wings.
        "alkesh" => &[([-0.48, -0.075, 0.164], 0.045), ([-0.48, -0.075, -0.164], 0.045)],
        "x304" => &[
            ([-0.492, -0.07, 0.058], 0.019),
            ([-0.492, -0.07, -0.058], 0.019),
            ([-0.463, -0.058, 0.084], 0.009),
            ([-0.463, -0.058, -0.084], 0.009),
            ([-0.466, -0.067, 0.176], 0.012),
            ([-0.466, -0.067, -0.176], 0.012),
            ([-0.466, -0.067, 0.208], 0.012),
            ([-0.466, -0.067, -0.208], 0.012),
        ],
        _ => &[],
    }
}

/// The model's engine nozzles in ship space (centre, radius), if it has any.
pub fn nozzles(hull: &HullDef) -> Vec<(Vec3, f32)> {
    let Some(t) = ship_transform(hull) else { return Vec::new() };
    model_nozzles(&hull.id).iter().map(|(p, r)| (t.transform_point(Vec3::from(*p)), r * t.scale.x)).collect()
}

pub fn manifest() -> &'static HashMap<String, ModelInfo> {
    static M: OnceLock<HashMap<String, ModelInfo>> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(include_str!("../assets/models/manifest.json")).expect("model manifest"))
}

/// Registers the in-memory `models://` asset source. Must run before DefaultPlugins.
pub fn register(app: &mut App) {
    let dir = Dir::default();
    for (name, bytes) in FILES {
        dir.insert_asset(Path::new(&format!("{name}.glb")), bytes);
    }
    app.register_asset_source("models", AssetSourceBuilder::default().with_reader(move || Box::new(MemoryAssetReader { root: dir.clone() })));
}

#[derive(Resource)]
pub struct Models {
    scenes: HashMap<String, Handle<Scene>>,
}

impl Models {
    pub fn scene(&self, name: &str) -> Option<Handle<Scene>> {
        self.scenes.get(name).cloned()
    }
}

pub fn load_models(mut commands: Commands, assets: Res<AssetServer>) {
    let scenes = FILES
        .iter()
        .map(|(name, _)| (name.to_string(), assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models://{name}.glb")))))
        .collect();
    commands.insert_resource(Models { scenes });
}

/// Where a hull's model goes inside the ship: centred on the hull's outline and scaled so
/// its top-down area matches the outline's (the colliders and shield are built from it).
/// Size (1 unit long) of the hull's imported or code-built model, if it has one.
pub fn model_size(hull: &str) -> Option<[f32; 3]> {
    manifest().get(hull).map(|m| m.size).or_else(|| crate::shipgen::size(hull))
}

pub fn ship_transform(hull: &HullDef) -> Option<Transform> {
    let size = model_size(&hull.id)?;
    let (lo, hi) = crate::meshes::art_bounds(hull);
    let (length, width) = (hi.x - lo.x, hi.y - lo.y);
    let scale = (length * width / size[2]).sqrt();
    let center = (lo + hi) / 2.0;
    Some(Transform::from_xyz(center.x, 0.0, center.y).with_scale(Vec3::splat(scale)))
}

/// Grows a hull's shield so it encloses the hull's imported model (with some room), and
/// gives it the model's height.
pub fn fit_shield(hull: &mut HullDef) {
    let (Some(size), Some(t)) = (model_size(&hull.id), ship_transform(hull)) else { return };
    let half = Vec3::from(size) * t.scale.x * 0.5;
    let sh = &mut hull.shield;
    // An ellipsoid through the box corners' extent: sqrt(3) times the half size, trimmed
    // because ship models are rarely boxes.
    let k = 1.32;
    sh.x = t.translation.x;
    sh.y = t.translation.z;
    sh.rx = sh.rx.max(half.x * k);
    sh.ry = sh.ry.max(half.z * k);
    sh.height = half.y * k * 1.15;
    // Round it out: shields are close to spheres, not flat discs.
    let mean = (sh.rx + sh.ry + sh.height) / 3.0;
    sh.rx = sh.rx.max(mean * 0.85);
    sh.ry = sh.ry.max(mean * 0.85);
    sh.height = sh.height.max(mean * 0.8);
}

/// Procedural paint for models that come without textures (see shaders/hull.wgsl), with
/// each ship's colours taken from reference stills of the show.
#[derive(Component, Clone)]
pub struct Plating(pub crate::fx::HullParams);

pub fn hull_plating(hull: &HullDef) -> Plating {
    // (style, main paint, second paint, roughness, metallic, plate size in metres, bump,
    // window colour, window density)
    let warm = [1.0, 0.78, 0.5];
    let cold = [0.7, 0.85, 1.0];
    let (style, base, accent, roughness, metallic, plate, bump, lights, windows) = match hull.id.as_str() {
        // The game's own fighters (SL-3, Pathos, Meera) come fully painted: they keep their
        // materials (style -1), only their lamps and engine glows are made to shine.
        "x302" | "glider" | "jumper" => (OWN_MATERIALS, [1.0; 3], [1.0; 3], 0.5, 0.5, 1.0, 0.0, cold, 0.0),
        // Weathered dark naval grey with lighter plates, cold-white windows.
        "x303" => (2.0, [0.22, 0.23, 0.24], [0.33, 0.34, 0.35], 0.7, 0.1, 5.0, 0.5, cold, 0.5),
        // Gunmetal with rust-brown plating, a few warm lights.
        "aurora" => (3.0, [0.24, 0.24, 0.25], [0.3, 0.19, 0.15], 0.6, 0.2, 5.5, 0.6, warm, 0.08),
        // Smooth silver.
        // Al'kesh: its own texture, with rows of warm amber windows added.
        "alkesh" => (5.0, [1.0, 1.0, 1.0], [1.0, 1.0, 1.0], 0.5, 0.5, 5.0, 0.0, [1.0, 0.68, 0.32], 0.55),
        // Asgard: even dark charcoal, finely etched, tiny white lights; lighter grey pillars.
        "asgard" => (4.0, [0.1, 0.105, 0.115], [0.21, 0.215, 0.225], 0.75, 0.15, 6.0, 0.6, [0.85, 0.93, 1.0], 0.5),
        _ => {
            let c = rgb(&hull.color);
            let ancient = hull.faction == "Ancient";
            let style = if ancient { 1.0 } else { 2.0 };
            let plate = (hull.radius * 0.07).clamp(1.4, 9.0);
            (style, [0.42 + c[0] * 0.05, 0.44 + c[1] * 0.05, 0.47 + c[2] * 0.05], [0.3, 0.31, 0.33], 0.55, 0.55, plate, 0.4, cold, 0.0)
        }
    };
    let seed = hull.id.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 97;
    // The colours above are as seen on screen (sRGB); the shader works in linear light.
    let lin = |c: [f32; 3]| {
        let l = Color::srgb(c[0], c[1], c[2]).to_linear();
        [l.red, l.green, l.blue]
    };
    let (base, accent) = (lin(base), lin(accent));
    Plating(crate::fx::HullParams {
        base: Vec4::new(base[0], base[1], base[2], roughness),
        accent: Vec4::new(accent[0], accent[1], accent[2], metallic),
        lights: Vec4::new(lights[0], lights[1], lights[2], windows),
        shape: Vec4::new(plate, style, bump, seed as f32),
    })
}

/// Plating style for models that keep their own materials.
pub const OWN_MATERIALS: f32 = -1.0;

/// Marks the gate model so its ring spins and its chevron lights follow the dialing.
#[derive(Component)]
pub struct GateModel;

/// A chevron light mesh of the gate model waiting to learn which chevron it is.
#[derive(Component)]
pub struct UnassignedChevron;

fn ancestor<'a, T: Component>(mut e: Entity, parents: &Query<&ChildOf>, q: &'a Query<&T>) -> Option<(Entity, &'a T)> {
    for _ in 0..32 {
        if let Ok(t) = q.get(e) {
            return Some((e, t));
        }
        e = parents.get(e).ok()?.parent();
    }
    None
}

/// Runs on freshly spawned model parts: paints untextured materials, finds the gate's ring
/// and chevron lights.
#[allow(clippy::too_many_arguments)]
pub fn fix_new_parts(
    mut commands: Commands,
    new_meshes: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>), Added<MeshMaterial3d<StandardMaterial>>>,
    new_names: Query<(Entity, &Name, &Transform), Added<Name>>,
    parents: Query<&ChildOf>,
    platings: Query<&Plating>,
    gates: Query<&GateModel>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut hull_mats: ResMut<Assets<crate::fx::HullMaterial>>,
    mut painted: Local<HashMap<u64, Handle<crate::fx::HullMaterial>>>,
    mut glowing: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>,
) {
    for (e, mat, mat_name) in &new_meshes {
        if let Some((_, plating)) = ancestor(e, &parents, &platings).filter(|(_, p)| p.0.shape.y == OWN_MATERIALS) {
            // Own materials: glTF emissive colours are in plain 0..1 units, which the
            // camera's exposure would dim to nothing. Lamps and engine glows get an emissive
            // that ignores exposure (alpha 0), bright enough to bloom.
            let _ = plating;
            let handle = match glowing.get(&mat.0.id()) {
                Some(h) => Some(h.clone()),
                None => {
                    let lit = mats.get(&mat.0).filter(|m| m.emissive.red + m.emissive.green + m.emissive.blue > 0.01).map(|m| {
                        let e = m.emissive;
                        let mut lit = m.clone();
                        lit.emissive = LinearRgba::new(e.red * 3.0, e.green * 3.0, e.blue * 3.0, 0.0);
                        lit
                    });
                    lit.map(|lit| {
                        let h = mats.add(lit);
                        glowing.insert(mat.0.id(), h.clone());
                        // The brightened material maps to itself, so it is never brightened twice.
                        glowing.insert(h.id(), h.clone());
                        h
                    })
                }
            };
            if let Some(handle) = handle.filter(|h| *h != mat.0) {
                commands.entity(e).insert(MeshMaterial3d(handle));
            }
            continue;
        }
        if let Some((root, plating)) = ancestor(e, &parents, &platings) {
            let untextured = mats.get(&mat.0).is_some_and(|m| m.base_color_texture.is_none());
            let windows_only = plating.0.shape.y > 4.5;
            if untextured {
                let handle = painted
                    .entry(root.to_bits())
                    .or_insert_with(|| hull_mats.add(crate::fx::hull_material(plating.0)))
                    .clone();
                commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle));
            } else if windows_only {
                // A textured model that gets lit windows: its own material, plus the windows.
                if let Some(base) = mats.get(&mat.0) {
                    let key = {
                        use std::hash::{Hash, Hasher};
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        (root.to_bits(), mat.0.id()).hash(&mut h);
                        h.finish()
                    };
                    let handle = painted
                        .entry(key)
                        .or_insert_with(|| hull_mats.add(crate::fx::HullMaterial { base: base.clone(), extension: crate::fx::HullExt { params: plating.0 } }))
                        .clone();
                    commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle));
                }
            }
        }
        if mat_name.is_some_and(|n| n.0.starts_with("ChevronLight")) && ancestor(e, &parents, &gates).is_some() {
            commands.entity(e).insert(UnassignedChevron);
        }
    }
    for (e, name, t) in &new_names {
        if name.as_str() == "Ring" && ancestor(e, &parents, &gates).is_some() {
            commands.entity(e).insert(GateSpin { base: Some(t.rotation), axis: None });
        }
    }
}

/// Once transforms are known, give each chevron light its number (by its angle around the
/// gate: 0 at the top, counter-clockwise like the game's chevrons) and its own lamp material.
/// The model only has lights on its front face, so each also gets a mirrored copy on the back.
pub fn assign_chevrons(
    mut commands: Commands,
    lights: Query<(Entity, &Aabb, &GlobalTransform, &Mesh3d), With<UnassignedChevron>>,
    gates: Query<(Entity, &GlobalTransform), With<GateModel>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let Ok((gate_entity, gate)) = gates.single() else { return };
    for (e, aabb, gt, mesh) in &lights {
        if *gt == GlobalTransform::IDENTITY {
            continue;
        }
        let to_gate = gate.affine().inverse() * gt.affine();
        let local = to_gate.transform_point3(Vec3::from(aabb.center));
        let angle = local.y.atan2(local.x);
        let step = std::f32::consts::TAU / 9.0;
        let index = (((angle - std::f32::consts::FRAC_PI_2) / step).round() as i32).rem_euclid(9) as usize;
        let mut lamp_mat = glow_material([0.35, 0.15, 0.08], 1.0);
        lamp_mat.cull_mode = None;
        let lamp = mats.add(lamp_mat);
        commands.entity(e).remove::<UnassignedChevron>().insert((MeshMaterial3d(lamp.clone()), ChevronLamp(index, lamp.clone())));
        // Mirror through the gate's plane, then stand it slightly proud of the back face.
        let mirrored = bevy::math::Affine3A::from_translation(Vec3::new(0.0, 0.0, -0.03))
            * bevy::math::Affine3A::from_scale(Vec3::new(1.0, 1.0, -1.0))
            * to_gate;
        commands.entity(gate_entity).with_child((
            mesh.clone(),
            MeshMaterial3d(lamp.clone()),
            Transform::from_matrix(Mat4::from(mirrored)),
            ChevronLamp(index, lamp),
        ));
    }
}

/// The same plating in the hull's darker accent paint (Aurora bow and stern).
pub fn accent_plating(hull: &HullDef) -> Plating {
    let mut p = hull_plating(hull).0;
    p.base = Vec4::new(p.accent.x, p.accent.y, p.accent.z, p.base.w);
    p.shape.w += 5.0;
    Plating(p)
}
