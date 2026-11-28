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
    sh.height = (half.y * k * 1.15).max(sh.rx.min(sh.ry) * 0.35);
}

/// Procedural plating for models that come without textures (see shaders/hull.wgsl).
/// Tau'ri ships: naval grey plates, darker armour bands, rivets, lit windows on big ships.
/// Ancient ships: smooth bronze-grey panels.
#[derive(Component, Clone)]
pub struct Plating(pub crate::fx::HullParams);

pub fn hull_plating(hull: &HullDef) -> Plating {
    let c = rgb(&hull.color);
    // Ancient and Asgard ships share the smooth, large-panel finish.
    let ancient = hull.faction == "Ancient" || hull.faction == "Asgard";
    // Plates of a few metres whatever the ship's size, bigger on capital ships.
    let plate = (hull.radius * 0.07).clamp(1.4, 9.0);
    let (base, accent, metallic, roughness) = if hull.id == "asgard" {
        // Asgard: smooth light grey, a slightly darker arrowhead.
        ([0.6, 0.62, 0.66], [0.47, 0.49, 0.53], 0.7, 0.35)
    } else if hull.id == "aurora" {
        // Aurora-class: light brown hull, dark brown bow and stern.
        ([0.6, 0.5, 0.38], [0.33, 0.24, 0.17], 0.6, 0.45)
    } else if ancient {
        ([0.5, 0.47, 0.42], [0.36, 0.34, 0.31], 0.75, 0.38)
    } else {
        ([0.42 + c[0] * 0.05, 0.44 + c[1] * 0.05, 0.47 + c[2] * 0.05], [0.25, 0.27, 0.3], 0.55, 0.55)
    };
    let windows = if hull.radius > 60.0 { 0.28 } else { 0.0 };
    let seed = hull.id.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 97;
    Plating(crate::fx::HullParams {
        base: Vec4::new(base[0], base[1], base[2], roughness),
        accent: Vec4::new(accent[0], accent[1], accent[2], metallic),
        lights: if ancient { Vec4::new(0.55, 0.8, 1.0, windows) } else { Vec4::new(1.0, 0.82, 0.55, windows) },
        shape: Vec4::new(plate, if ancient { 1.0 } else { 0.0 }, 0.6, seed as f32),
    })
}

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
    mats: Res<Assets<StandardMaterial>>,
    mut hull_mats: ResMut<Assets<crate::fx::HullMaterial>>,
    mut painted: Local<HashMap<u64, Handle<crate::fx::HullMaterial>>>,
) {
    for (e, mat, mat_name) in &new_meshes {
        if let Some((root, plating)) = ancestor(e, &parents, &platings) {
            let untextured = mats.get(&mat.0).is_some_and(|m| m.base_color_texture.is_none());
            if untextured {
                let handle = painted
                    .entry(root.to_bits())
                    .or_insert_with(|| hull_mats.add(crate::fx::hull_material(plating.0)))
                    .clone();
                commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle));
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
