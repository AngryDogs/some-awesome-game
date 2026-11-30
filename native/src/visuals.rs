//! Mirrors the simulation into Bevy entities: asteroids, ships with shields and engine
//! glow, ore, missiles, GPU particles, the Stargate, the DHD, Atlantis, the planet, the
//! starfield, the hyperspace / wormhole tunnel and the chase camera.

use crate::data::{data, rgb};
use crate::meshes;
use crate::sim::*;
use bevy::core_pipeline::bloom::Bloom;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

pub const PARTICLE_POOL: usize = 1800;

#[derive(Component)]
pub struct MainCamera;
#[derive(Component)]
pub struct RockVis(pub u64);
#[derive(Component)]
pub struct ShipVis(pub u64, pub String);
#[derive(Component)]
pub struct OreVis(pub u64);
#[derive(Component)]
pub struct MissileVis(pub u64);
#[derive(Component)]
pub struct ParticleVis(pub usize);
/// A rock chunk from the particle list (the rest are puffs).
#[derive(Component)]
pub struct ChunkVis(pub usize);
const CHUNK_POOL: usize = 160;
/// A small, hot spark (gun impacts and the like), drawn as before as a solid glowing streak.
#[derive(Component)]
pub struct SparkVis(pub usize);
const SPARK_POOL: usize = 600;
/// A bullet in flight: a glowing tracer streak.
#[derive(Component)]
pub struct TracerVis(pub usize);
const TRACER_POOL: usize = 700;
#[derive(Component)]
pub struct ShieldVis(pub u64, pub Handle<crate::fx::ShieldMaterial>);
/// An exhaust plume at a nozzle: the ship, the nozzle radius and the plume's material.
#[derive(Component)]
pub struct Plume {
    pub ship: u64,
    pub radius: f32,
    pub mat: Handle<crate::fx::PlumeMaterial>,
}
/// Atlantis's shield bubble and its material.
#[derive(Component)]
pub struct CityShield(pub Handle<crate::fx::ShieldMaterial>);

#[derive(Component)]
pub struct SystemVis;
/// The gate's spinning glyph ring. `base` is the imported model's own rotation for that
/// part (None for the built-in ring); `axis` is the gate's axis in the part's own frame,
/// found once its world transform is known.
#[derive(Component)]
pub struct GateSpin {
    pub base: Option<Quat>,
    pub axis: Option<Vec3>,
}
#[derive(Component)]
pub struct ChevronLamp(pub usize, pub Handle<StandardMaterial>);
#[derive(Component)]
pub struct Horizon(pub Handle<crate::fx::HorizonMaterial>);
#[derive(Component)]
/// A kawoosh surface: its material and its size (negative: the inner column, turning the
/// other way).
pub struct Kawoosh(pub Handle<crate::fx::HorizonMaterial>, pub f32);
#[derive(Component)]
pub struct GateLight;
#[derive(Component)]
pub struct Sky;
#[derive(Component)]
pub struct Tunnel;
#[derive(Component)]
pub struct TunnelWall(pub Handle<crate::fx::TravelMaterial>);
/// The hyperspace window: the one a ship flies into (`false`) or the one it comes out of.
#[derive(Component)]
/// A hyperspace window layer: exit (true) or entry window, its material, and its layer
/// (0 in front; deeper layers sit further into the window, smaller and dimmer).
pub struct HyperWindow(pub bool, pub Handle<crate::fx::TravelMaterial>, pub u8);
#[derive(Component)]
pub struct Spinner(pub Vec3);

#[derive(Resource)]
pub struct Art {
    rocks: Vec<Handle<Mesh>>,
    rock_mats: HashMap<String, Handle<crate::fx::RockMaterial>>,
    pub rock_chunks: Vec<Handle<Mesh>>,
    /// Module models per (kind, level): base, optional turning barrel, material.
    /// Code-built ships (hull, accent, glow meshes).
    proc_ships: HashMap<String, (Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)>,
    hulls: HashMap<String, (Handle<Mesh>, Handle<Mesh>, Handle<StandardMaterial>, Handle<StandardMaterial>)>,
    pub sphere: Handle<Mesh>,
    /// A smooth, finely divided sphere for shields.
    pub shield_sphere: Handle<Mesh>,
    /// Ore pickups: rock nuggets with crystals (mesh pairs), and each ore's crystal material.
    ore_nuggets: Vec<(Handle<Mesh>, Handle<Mesh>)>,
    ore_mats: HashMap<String, Handle<StandardMaterial>>,
    /// Particle puffs: one material for all smoke, one for all fire; each puff's colour and
    /// strength travel in its MeshTag, so they draw in large batches.
    puff_smoke: Handle<crate::fx::PuffMaterial>,
    puff_fire: Handle<crate::fx::PuffMaterial>,
    /// Coarser spheres for particles (puffs) and for sparks and tracers.
    puff_mesh: Handle<Mesh>,
    small_sphere: Handle<Mesh>,
    /// Tracer materials: the player's rounds, the enemy's, plasma bolts.
    tracer_mats: [Handle<StandardMaterial>; 3],
    missile_mesh: Handle<Mesh>,
    missile_mat: Handle<StandardMaterial>,
    drone_mat: Handle<StandardMaterial>,
    engine_glow: Handle<StandardMaterial>,
    nozzle_glow: Handle<StandardMaterial>,
    plume_mesh: Handle<Mesh>,
    debris_mat: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct CameraRig {
    pub zoom: f32,
    /// Where the mouse wheel wants the zoom; `zoom` glides toward it.
    pub zoom_target: f32,
    pub rot: Quat,
    pub far_view: bool,
    pub orbit: f32,
    /// Mouse look: how far the camera has swung round the ship (radians).
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        CameraRig { zoom: 1.0, zoom_target: 1.0, rot: Quat::from_rotation_y(-FRAC_PI_2), far_view: false, orbit: 0.0, yaw: 0.0, pitch: 0.0 }
    }
}

pub fn glow_material(color: [f32; 3], k: f32) -> StandardMaterial {
    let l = Color::srgb(color[0], color[1], color[2]).to_linear();
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(l.red * k, l.green * k, l.blue * k, 1.0)),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        fog_enabled: false,
        ..default()
    }
}

pub fn setup_art(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut rock_materials: ResMut<Assets<crate::fx::RockMaterial>>,
    mut puff_mats: ResMut<Assets<crate::fx::PuffMaterial>>,
) {
    let rocks = (0..meshes::ROCK_VARIANTS).map(|i| meshes.add(meshes::rock_mesh(i))).collect();
    // Asteroid surfaces: plain rock, and for each ore a rock tinted by it with veins of it.
    let rock_params = |tint: [f32; 3], ore: [f32; 3], amount: f32| crate::fx::RockParams {
        base: Vec4::new(tint[0], tint[1], tint[2], 0.92),
        ore: Vec4::new(ore[0], ore[1], ore[2], amount),
        // A faint glow in the ore veins.
        extra: Vec4::new(0.3, 1.0, 1.0, 0.0),
    };
    let mut rock_mats = HashMap::new();
    rock_mats.insert("rock".to_string(), rock_materials.add(crate::fx::rock_material(rock_params(crate::sim::rock_tint(&[]), [0.0; 3], 0.0))));
    let mut ore_mats = HashMap::new();
    for m in &data().materials {
        let tint = rock_tint(&[(m.id.clone(), 0.7)]);
        rock_mats.insert(m.id.clone(), rock_materials.add(crate::fx::rock_material(rock_params(tint, rgb(&m.color), 0.85))));
        // Crystals: the ore's colour, glassy and glowing from within.
        let c = rgb(&m.color);
        let l = Color::srgb(c[0], c[1], c[2]).to_linear();
        ore_mats.insert(
            m.id.clone(),
            mats.add(StandardMaterial {
                base_color: Color::srgb(c[0], c[1], c[2]),
                emissive: LinearRgba::rgb(l.red * 1.6, l.green * 1.6, l.blue * 1.6),
                perceptual_roughness: 0.12,
                reflectance: 0.8,
                ..default()
            }),
        );
    }
    let mut hulls = HashMap::new();
    for h in &data().hulls {
        let body = meshes.add(meshes::hull_mesh(h));
        let edges = meshes.add(meshes::hull_edges(h));
        let body_mat = mats.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.55, perceptual_roughness: 0.45, ..default() });
        let edge_mat = mats.add(glow_material(rgb(&h.color), 2.2));
        hulls.insert(h.id.clone(), (body, edges, body_mat, edge_mat));
    }
    let missile_mesh = meshes.add(Capsule3d::new(1.6, 9.0).mesh().build().rotated_by(Quat::from_rotation_z(FRAC_PI_2)));
    commands.insert_resource(Art {
        rocks,
        rock_mats,
        rock_chunks: (0..4).map(|i| meshes.add(crate::meshes::chunk_mesh(i))).collect(),
        proc_ships: data()
            .hulls
            .iter()
            .filter_map(|h| crate::shipgen::build(&h.id).map(|p| (h.id.clone(), (meshes.add(p.hull), meshes.add(p.accent), meshes.add(p.glow)))))
            .collect(),
        hulls,
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(3).expect("sphere")),
        shield_sphere: meshes.add(Sphere::new(1.0).mesh().uv(96, 48)),
        ore_nuggets: (0..4).map(|i| {
            let (rock, crystals) = crate::meshes::ore_nugget(i);
            (meshes.add(rock), meshes.add(crystals))
        }).collect(),
        ore_mats,
        puff_smoke: puff_mats.add(crate::fx::PuffMaterial { params: crate::fx::PuffParams { color: Vec4::ONE, mode: Vec4::ZERO } }),
        puff_fire: puff_mats.add(crate::fx::PuffMaterial { params: crate::fx::PuffParams { color: Vec4::ONE, mode: Vec4::new(1.0, 0.0, 0.0, 0.0) } }),
        puff_mesh: meshes.add(Sphere::new(1.0).mesh().ico(2).expect("sphere")),
        small_sphere: meshes.add(Sphere::new(1.0).mesh().ico(1).expect("sphere")),
        tracer_mats: [mats.add(glow_material([1.0, 0.82, 0.45], 14.0)), mats.add(glow_material([1.0, 0.42, 0.3], 14.0)), mats.add(glow_material([1.0, 0.62, 0.25], 16.0))],
        missile_mesh,
        missile_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.75, 0.78), metallic: 0.8, perceptual_roughness: 0.3, ..default() }),
        drone_mat: mats.add(glow_material([1.0, 0.7, 0.3], 8.0)),
        nozzle_glow: mats.add(glow_material([1.0, 0.78, 0.5], 9.0)),
        plume_mesh: meshes.add(crate::fx::plume_mesh(24, 24)),
        debris_mat: mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.38, 0.34), perceptual_roughness: 0.95, ..default() }),
        engine_glow: mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::new(1.2, 2.4, 4.5, 1.0)), unlit: true, ..default() }),
    });
}

/// Camera, lights, starfield, particle pool and the travel tunnel: things that live for
/// the whole session.
pub fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    art: Res<Art>,
    mut travel_mats: ResMut<Assets<crate::fx::TravelMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Camera { hdr: true, clear_color: ClearColorConfig::Custom(Color::srgb(0.004, 0.006, 0.014)), ..default() },
        Projection::Perspective(PerspectiveProjection { fov: 70f32.to_radians(), near: 1.0, far: 400_000.0, ..default() }),
        Tonemapping::TonyMcMapface,
        Bloom { intensity: 0.22, ..Bloom::NATURAL },
        // Temporal anti-aliasing: smooths the sparkle of fine texture and normal-map detail
        // on the ships as they move (multisampling only smooths edges).
        Msaa::Off,
        bevy::core_pipeline::experimental::taa::TemporalAntiAliasing::default(),
        Transform::from_xyz(0.0, 100.0, 300.0).looking_at(Vec3::ZERO, Vec3::Y),
        MainCamera,
    ));
    commands.spawn((
        DirectionalLight { illuminance: 9000.0, shadows_enabled: false, ..default() },
        Transform::from_xyz(0.6, 0.8, 0.35).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(AmbientLight { color: Color::srgb(0.55, 0.62, 0.8), brightness: 130.0, affects_lightmapped_meshes: false });

    // Starfield: one mesh of thousands of tiny octahedra on a huge sphere, coloured by
    // star temperature, plus a faint band of the galaxy.
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut rng = SeededRng::new(77);
    for i in 0..4200 {
        let band = i % 3 == 0;
        let mut d = Vec3::new(rng.next() * 2.0 - 1.0, rng.next() * 2.0 - 1.0, rng.next() * 2.0 - 1.0).normalize_or(Vec3::Y);
        if band {
            d.y *= 0.12;
            d = d.normalize();
        }
        let r = 150_000.0;
        let size = (60.0 + rng.next().powi(6) * 420.0) * if band { 0.8 } else { 1.0 };
        let t = rng.next();
        let bright = 0.6 + rng.next().powi(3) * 5.0;
        let c = if t < 0.15 { [1.0, 0.75, 0.55] } else if t < 0.35 { [0.7, 0.8, 1.0] } else { [1.0, 0.97, 0.92] };
        let l = Color::srgb(c[0], c[1], c[2]).to_linear();
        let color = [l.red * bright, l.green * bright, l.blue * bright, 1.0];
        let center = d * r;
        let base = pos.len() as u32;
        for v in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z] {
            pos.push((center + v * size).to_array());
            col.push(color);
        }
        for f in [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]] {
            idx.extend(f.iter().map(|k| base + k));
        }
    }
    let stars = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    commands.spawn((
        Mesh3d(meshes.add(stars)),
        MeshMaterial3d(mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, ..default() })),
        Transform::default(),
        Sky,
    ));

    for i in 0..8 {
        commands.spawn((PointLight { intensity: 0.0, range: 100.0, shadows_enabled: false, ..default() }, Transform::default(), FlashLight(i)));
    }
    // Particles: soft puffs (smoke, dust, fire, sparks), and tumbling rock chunks.
    for i in 0..PARTICLE_POOL {
        commands.spawn((Mesh3d(art.puff_mesh.clone()), MeshMaterial3d(art.puff_smoke.clone()), bevy::render::mesh::MeshTag(0), Transform::default(), Visibility::Hidden, ParticleVis(i)));
    }
    for i in 0..TRACER_POOL {
        commands.spawn((Mesh3d(art.small_sphere.clone()), MeshMaterial3d(art.tracer_mats[0].clone()), Transform::default(), Visibility::Hidden, TracerVis(i)));
    }
    for i in 0..SPARK_POOL {
        commands.spawn((Mesh3d(art.small_sphere.clone()), MeshMaterial3d(art.debris_mat.clone()), Transform::default(), Visibility::Hidden, SparkVis(i)));
    }
    for i in 0..CHUNK_POOL {
        commands.spawn((Mesh3d(art.rock_chunks[i % art.rock_chunks.len()].clone()), MeshMaterial3d(art.debris_mat.clone()), Transform::default(), Visibility::Hidden, ChunkVis(i)));
    }

    // Tunnel: an open tube around the camera in transit, drawn by the travel shader
    // (hyperspace streaks or the wormhole).
    let tube = travel_mats.add(crate::fx::TravelMaterial { params: crate::fx::TravelParams { mode: Vec4::new(0.0, 1.0, 1.0, 1.0), extra: Vec4::ONE } });
    commands
        .spawn((Transform::default(), Visibility::Hidden, Tunnel))
        .with_children(|t| {
            t.spawn((Mesh3d(meshes.add(crate::fx::tube_mesh(140.0, 7000.0, 96, 64))), MeshMaterial3d(tube.clone()), Transform::default(), TunnelWall(tube)));
        });

    // Hyperspace windows: a swirling vortex disc for going in, and one for coming out.
    let disc = meshes.add(Circle::new(1.0).mesh().resolution(64).build());
    for exit in [false, true] {
        for layer in 0..3u8 {
            // Each layer runs its own pattern (a different time rate).
            let rate = [1.0, 1.31, 0.77][layer as usize];
            let m = travel_mats.add(crate::fx::TravelMaterial { params: crate::fx::TravelParams { mode: Vec4::new(crate::fx::TRAVEL_WINDOW, 1.0, rate, 0.0), extra: Vec4::new(if layer == 0 { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0) } });
            commands.spawn((Mesh3d(disc.clone()), MeshMaterial3d(m.clone()), Transform::default(), Visibility::Hidden, HyperWindow(exit, m, layer)));
        }
    }
}

/// Rebuild the per-system scenery (gate, DHD, Atlantis, planet) after arriving somewhere.
pub fn build_system(
    mut commands: Commands,
    mut sim: ResMut<Sim>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<SystemVis>>,
    art: Res<Art>,
    models: Res<crate::models::Models>,
    mut shield_mats: ResMut<Assets<crate::fx::ShieldMaterial>>,
    mut horizon_mats: ResMut<Assets<crate::fx::HorizonMaterial>>,
) {
    if !sim.system_changed {
        return;
    }
    sim.system_changed = false;
    for e in &old {
        commands.entity(e).despawn();
    }
    let sys = data().system(&sim.system);
    let stone = mats.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.98, 0.95),
        emissive: LinearRgba::rgb(0.03, 0.035, 0.045),
        metallic: 0.3,
        perceptual_roughness: 0.6,
        ..default()
    });

    // Stargate.
    let horizon_mat = horizon_mats.add(crate::fx::HorizonMaterial { params: crate::fx::HorizonParams { mode: Vec4::new(0.0, 1.0, 0.0, 1.0), shape: Vec4::new(GATE_INNER, GATE_INNER * 0.42, GATE_INNER * 0.022, 0.0) }, additive: false });
    let kawoosh_mat = horizon_mats.add(crate::fx::HorizonMaterial { params: crate::fx::HorizonParams { mode: Vec4::new(1.0, 1.0, 0.0, 1.0), shape: Vec4::ZERO }, additive: false });
    let lamp_off = [0.35, 0.15, 0.08];
    commands
        .spawn((Transform::from_translation(sim.gate.pos), Visibility::Visible, SystemVis))
        .with_children(|g| {
            // The imported Stargate, sized so its opening matches the event horizon. Its
            // glyph ring and chevron lights are found once spawned (models::fix_new_parts).
            let gate_model = models.scene("gate").zip(crate::models::manifest().get("gate"));
            let has_gate_model = gate_model.is_some();
            if let Some((scene, info)) = gate_model {
                let diameter = GATE_INNER / info.inner_radius;
                g.spawn((SceneRoot(scene), Transform::from_scale(Vec3::splat(diameter)), crate::models::GateModel));
            } else {
                g.spawn((Mesh3d(meshes.add(meshes::gate_ring(68.0, GATE_RADIUS + 2.0, 12.0))), MeshMaterial3d(stone.clone()), Transform::default()));
                g.spawn((Mesh3d(meshes.add(meshes::gate_ring(GATE_INNER - 1.0, 68.5, 9.0))), MeshMaterial3d(stone.clone()), Transform::default(), GateSpin { base: None, axis: None }));
            }
            let chev = meshes.add(meshes::chevron());
            for i in (0..9).filter(|_| !has_gate_model) {
                let a = FRAC_PI_2 + i as f32 * TAU / 9.0;
                let lamp = mats.add(glow_material(lamp_off, 1.0));
                // Chevrons stand proud of both faces with a lamp on each side, so the
                // gate reads the same from either approach.
                g.spawn((Mesh3d(chev.clone()), MeshMaterial3d(stone.clone()), Transform::from_xyz(a.cos() * 77.0, a.sin() * 77.0, 0.0)
                    .with_rotation(Quat::from_rotation_z(a - FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(1.2, 1.35, 1.2))))
                    .with_children(|c| {
                        for side in [1.0, -1.0] {
                            c.spawn((Mesh3d(art.sphere.clone()), MeshMaterial3d(lamp.clone()), Transform::from_xyz(0.0, 6.4 * side, 1.5).with_scale(Vec3::new(4.0, 1.0, 3.2)), ChevronLamp(i, lamp.clone())));
                        }
                    });
            }
            g.spawn((Mesh3d(meshes.add(crate::fx::disc_mesh(GATE_INNER, 48, 128))), MeshMaterial3d(horizon_mat.clone()), Transform::default(), Visibility::Hidden, Horizon(horizon_mat)));
            let kawoosh_mesh = meshes.add(crate::fx::kawoosh_mesh(144, 80));
            g.spawn((Mesh3d(kawoosh_mesh.clone()), MeshMaterial3d(kawoosh_mat.clone()), Transform::default(), Visibility::Hidden, Kawoosh(kawoosh_mat.clone(), 1.0)));
            // A churning inner column, turning the other way, pushed out a little further.
            g.spawn((Mesh3d(kawoosh_mesh), MeshMaterial3d(kawoosh_mat.clone()), Transform::default(), Visibility::Hidden, Kawoosh(kawoosh_mat, -0.62)));
            g.spawn((PointLight { color: Color::srgb(0.5, 0.7, 1.0), intensity: 0.0, range: 1500.0, radius: 40.0, ..default() }, Transform::from_xyz(0.0, 0.0, 40.0), GateLight));
        });
    // No DHD in space: the ship dials the gate itself.
    // Atlantis.
    if let Some(st) = sim.station {
        let a = meshes::atlantis();
        let metal = mats.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.7, perceptual_roughness: 0.35, ..default() });
        let glow = mats.add(StandardMaterial { base_color: Color::LinearRgba(LinearRgba::new(2.5, 2.5, 2.5, 1.0)), unlit: true, ..default() });
        // The city shield works like the ships' shields: invisible until something strikes
        // it, then glowing where it was hit, with a wave running round the bubble.
        let mut city_shield = crate::fx::ShieldMaterial::new([0.35, 0.6, 1.0], 0.0, 0.0, 1.0);
        city_shield.params.color.w = 0.45;
        let bubble = shield_mats.add(city_shield);
        commands
            .spawn((Transform::from_translation(st), Visibility::Visible, SystemVis))
            .with_children(|c| {
                if let Some(scene) = models.scene("atlantis") {
                    // The imported city ship, as wide as the city shield allows.
                    c.spawn((SceneRoot(scene), Transform::from_xyz(0.0, -CITY_SHIELD_DROP, 0.0).with_scale(Vec3::splat(CITY_SHIELD * 1.48))));
                } else {
                    c.spawn((Mesh3d(meshes.add(a.metal)), MeshMaterial3d(metal.clone()), Transform::default()));
                    c.spawn((Mesh3d(meshes.add(a.towers)), MeshMaterial3d(metal), Transform::default()));
                    c.spawn((Mesh3d(meshes.add(a.glow)), MeshMaterial3d(glow), Transform::default()));
                }
                c.spawn((Mesh3d(art.shield_sphere.clone()), MeshMaterial3d(bubble.clone()), Transform::from_xyz(0.0, -crate::sim::CITY_SHIELD_DROP, 0.0).with_scale(crate::sim::CITY_SHIELD_RADII), CityShield(bubble)));
                c.spawn((PointLight { color: Color::srgb(0.7, 0.8, 1.0), intensity: 2.5e8, range: 4500.0, radius: 200.0, ..default() }, Transform::from_xyz(0.0, 400.0, 0.0)));
            });
    }
    // The system's planet, far off.
    let p = &sys.planet;
    let dir = Vec3::new(p.x, -p.radius * 0.4, p.y).normalize_or(Vec3::new(1.0, -0.3, 0.5));
    let distance = 70_000.0;
    let radius = (p.radius * 40.0).clamp(6000.0, 30_000.0);
    let seed = sim.system.bytes().fold(3i64, |h, b| h * 31 + b as i64) % 10_000;
    let (surface, clouds) = meshes::planet_texture(&p.kind, seed);
    let sphere = meshes.add(meshes::uv_sphere(1.0));
    commands
        .spawn((Transform::from_translation(dir * distance).with_scale(Vec3::splat(radius)), Visibility::Visible, SystemVis, Spinner(Vec3::Y * 0.004)))
        .with_children(|c| {
            c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(mats.add(StandardMaterial { base_color_texture: Some(images.add(surface)), perceptual_roughness: 0.8, fog_enabled: false, ..default() })), Transform::default()));
            c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(mats.add(StandardMaterial {
                base_color_texture: Some(images.add(clouds)), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, fog_enabled: false, ..default()
            })), Transform::from_scale(Vec3::splat(1.015))));
            let tint = rgb(&sys.tint);
            c.spawn((Mesh3d(sphere), MeshMaterial3d(mats.add(StandardMaterial {
                base_color: Color::LinearRgba(LinearRgba::new(tint[0] * 0.25, tint[1] * 0.3, tint[2] * 0.45, 0.25)), unlit: true,
                alpha_mode: AlphaMode::Add, cull_mode: Some(bevy::render::render_resource::Face::Front), fog_enabled: false, ..default()
            })), Transform::from_scale(Vec3::splat(1.06))));
        });
}

pub fn spin(time: Res<Time>, mut q: Query<(&Spinner, &mut Transform)>) {
    for (s, mut t) in &mut q {
        t.rotate(Quat::from_scaled_axis(s.0 * time.delta_secs()));
    }
}


/// How a rock's cut-up mesh was last built (number of cuts, their total depth, when).
#[derive(Component, Default)]
pub struct RockCuts(usize, f32, f32);

pub fn sync_rocks(
    mut commands: Commands,
    sim: Res<Sim>,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(Entity, &RockVis, &mut Transform, &mut Mesh3d, &mut RockCuts)>,
) {
    let index: HashMap<u64, usize> = sim.rocks.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let mut seen = std::collections::HashSet::new();
    for (e, v, mut t, mut mesh, mut built) in &mut q {
        match index.get(&v.0) {
            Some(&i) => {
                let r = &sim.rocks[i];
                t.translation = r.pos;
                t.rotation = r.rotation();
                t.scale = Vec3::splat(r.radius);
                seen.insert(v.0);
                // Chunks cut out: rebuild its own mesh when the cuts change.
                let depth: f32 = r.cuts.iter().map(|c| c.w).sum();
                // At most every 0.12 s per rock: under a minigun the cuts change every frame.
                if (r.cuts.len() != built.0 || (depth - built.1).abs() > 0.004) && sim.time - built.2 > 0.12 {
                    let base = art.rocks[r.variant % art.rocks.len()].clone();
                    if let Some(cut) = meshes.get(&base).map(|m| crate::meshes::cut_rock(m, &r.cuts)) {
                        // Replace this rock's own mesh (never the shared one).
                        if mesh.0 != base {
                            meshes.remove(&mesh.0);
                        }
                        mesh.0 = meshes.add(cut);
                    }
                    *built = RockCuts(r.cuts.len(), depth, sim.time);
                }
            }
            None => {
                if !art.rocks.contains(&mesh.0) {
                    meshes.remove(&mesh.0);
                }
                commands.entity(e).despawn()
            }
        }
    }
    for r in &sim.rocks {
        if seen.contains(&r.id) {
            continue;
        }
        let mat = art.rock_mats.get(r.dominant()).or_else(|| art.rock_mats.get("rock")).cloned().unwrap();
        commands.spawn((
            Mesh3d(art.rocks[r.variant % art.rocks.len()].clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(r.pos).with_rotation(r.rotation()).with_scale(Vec3::splat(r.radius)),
            RockVis(r.id),
            RockCuts::default(),
        ));
    }
}

pub fn sync_ores(mut commands: Commands, sim: Res<Sim>, art: Res<Art>, mut q: Query<(Entity, &OreVis, &mut Transform)>) {
    let index: HashMap<u64, usize> = sim.ores.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
    let mut seen = std::collections::HashSet::new();
    for (e, v, mut t) in &mut q {
        match index.get(&v.0) {
            Some(&i) => {
                let o = &sim.ores[i];
                t.translation = o.pos;
                t.rotation = Quat::from_euler(EulerRot::XYZ, o.angle, o.angle * 0.7, 0.0);
                seen.insert(v.0);
            }
            None => commands.entity(e).despawn(),
        }
    }
    for o in &sim.ores {
        if seen.contains(&o.id) {
            continue;
        }
        let Some(mat) = art.ore_mats.get(&o.material).cloned() else { continue };
        // A rock nugget with glowing crystals of the ore growing out of it.
        let (rock, crystals) = art.ore_nuggets[(o.id % art.ore_nuggets.len() as u64) as usize].clone();
        commands
            .spawn((Transform::from_translation(o.pos).with_scale(Vec3::splat(4.5)), Visibility::Visible, OreVis(o.id)))
            .with_children(|n| {
                n.spawn((Mesh3d(rock), MeshMaterial3d(art.debris_mat.clone()), Transform::from_scale(Vec3::splat(0.55))));
                n.spawn((Mesh3d(crystals), MeshMaterial3d(mat), Transform::default()));
            });
    }
}

pub fn sync_missiles(mut commands: Commands, sim: Res<Sim>, art: Res<Art>, mut q: Query<(Entity, &MissileVis, &mut Transform)>) {
    let index: HashMap<u64, usize> = sim.missiles.iter().enumerate().map(|(i, m)| (m.id, i)).collect();
    let mut seen = std::collections::HashSet::new();
    for (e, v, mut t) in &mut q {
        match index.get(&v.0) {
            Some(&i) => {
                let m = &sim.missiles[i];
                t.translation = m.pos;
                t.rotation = Quat::from_rotation_arc(Vec3::X, m.dir.normalize_or(Vec3::X));
                seen.insert(v.0);
            }
            None => commands.entity(e).despawn(),
        }
    }
    for m in &sim.missiles {
        if seen.contains(&m.id) {
            continue;
        }
        let rot = Quat::from_rotation_arc(Vec3::X, m.dir.normalize_or(Vec3::X));
        if m.kind == Kind::Drone {
            commands.spawn((Mesh3d(art.sphere.clone()), MeshMaterial3d(art.drone_mat.clone()), Transform::from_translation(m.pos).with_scale(Vec3::new(5.0, 2.5, 2.5)).with_rotation(rot), MissileVis(m.id)));
        } else {
            commands.spawn((Mesh3d(art.missile_mesh.clone()), MeshMaterial3d(art.missile_mat.clone()), Transform::from_translation(m.pos).with_rotation(rot), MissileVis(m.id)));
        }
    }
}

/// Everything needed to put a ship on screen.
#[derive(bevy::ecs::system::SystemParam)]
pub struct ShipSpawner<'w> {
    pub art: Res<'w, Art>,
    pub models: Res<'w, crate::models::Models>,
    pub shield_mats: ResMut<'w, Assets<crate::fx::ShieldMaterial>>,
    pub hull_mats: ResMut<'w, Assets<crate::fx::HullMaterial>>,
    pub plume_mats: ResMut<'w, Assets<crate::fx::PlumeMaterial>>,
}

/// Spawns a ship's visuals (hull, shield, engine glow) under a new entity and
/// returns it. `id` ties the shield, engines and turrets to the simulated ship.
pub fn spawn_ship(commands: &mut Commands, sp: &mut ShipSpawner, ship: &Ship, light: bool) -> Entity {
    let art = &sp.art;
    let h = &ship.stats.hull;
    let id = ship.id;
    let (body, edges, body_mat, edge_mat) = art.hulls.get(&h.id).cloned().expect("hull art");
    let (c, radii) = ship.shield_shape();
    let shield_mat = sp.shield_mats.add(crate::fx::ShieldMaterial::new(rgb(&h.shield_color), 0.0, 0.0, 1.0));
    let model = sp.models.scene(&h.id).zip(crate::models::ship_transform(h));
    let proc = art.proc_ships.get(&h.id).cloned().zip(crate::models::ship_transform(h));
    let (main, dark) = if proc.is_some() {
        (Some(sp.hull_mats.add(crate::fx::hull_material(crate::models::hull_plating(h).0))), Some(sp.hull_mats.add(crate::fx::hull_material(crate::models::accent_plating(h).0))))
    } else {
        (None, None)
    };
    commands
        .spawn((Transform::from_translation(ship.pos).with_rotation(ship.rot), Visibility::Visible))
        .with_children(|p| {
            // The imported model, a ship built in code, or the hull built from its line art.
            if let Some((scene, transform)) = model {
                p.spawn((SceneRoot(scene), transform, crate::models::hull_plating(h)));
            } else if let Some(((hull_mesh, accent_mesh, glow_mesh), transform)) = proc {
                p.spawn((transform, Visibility::Inherited)).with_children(|m| {
                    m.spawn((Mesh3d(hull_mesh), MeshMaterial3d(main.unwrap())));
                    m.spawn((Mesh3d(accent_mesh), MeshMaterial3d(dark.unwrap())));
                    // Ancient engines and lights glow warm white, Asgard ones blue.
                    let glow = if h.faction == "Ancient" { art.nozzle_glow.clone() } else { art.engine_glow.clone() };
                    m.spawn((Mesh3d(glow_mesh), MeshMaterial3d(glow)));
                });
            } else {
                p.spawn((Mesh3d(body), MeshMaterial3d(body_mat), Transform::default()));
                p.spawn((Mesh3d(edges), MeshMaterial3d(edge_mat), Transform::default()));
            }
            // Modules are not drawn: they are part of the ship, and weapons fire from their
            // mounts.
            p.spawn((Mesh3d(art.shield_sphere.clone()), MeshMaterial3d(shield_mat.clone()), Transform::from_translation(c).with_scale(radii), ShieldVis(id, shield_mat)));
            // Exhaust only where the model has real nozzles: a glowing face in each, and a
            // soft, turbulent plume that grows with thrust.
            let c = rgb(&h.exhaust);
            let l = Color::srgb(c[0], c[1], c[2]).to_linear();
            for (k, (at, r)) in crate::models::nozzles(h).into_iter().enumerate() {
                let mat = sp.plume_mats.add(crate::fx::PlumeMaterial {
                    params: crate::fx::PlumeParams { color: Vec4::new(l.red, l.green, l.blue, 2.2), state: Vec4::new(0.0, (id % 97) as f32 * 3.1 + k as f32 * 1.7, 1.0, 0.0) },
                });
                p.spawn((Transform::from_translation(at), Visibility::Inherited)).with_children(|e| {
                    e.spawn((Mesh3d(art.plume_mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_scale(Vec3::new(r * 3.0, r * 0.85, r * 0.85)), Plume { ship: id, radius: r, mat }));
                });
            }
            if light {
                p.spawn((PointLight { color: Color::srgb(0.9, 0.95, 1.0), intensity: 7.0e5, range: 600.0, ..default() }, Transform::from_xyz(h.radius * 1.5, h.radius * 0.6 + 20.0, 0.0)));
            }
        })
        .id()
}

pub fn sync_ships(mut commands: Commands, sim: Res<Sim>, mut sp: ShipSpawner, mut q: Query<(Entity, &ShipVis, &mut Transform, &mut Visibility)>) {
    let index: HashMap<u64, usize> = sim.ships.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut seen = std::collections::HashSet::new();
    for (e, v, mut t, mut vis) in &mut q {
        match index.get(&v.0) {
            Some(&i) if sim.ships[i].stats.hull.id == v.1 => {
                let s = &sim.ships[i];
                t.translation = s.pos;
                t.rotation = s.rot;
                *vis = if s.alive && !s.hidden { Visibility::Visible } else { Visibility::Hidden };
                seen.insert(v.0);
            }
            _ => commands.entity(e).despawn(),
        }
    }
    for s in &sim.ships {
        if seen.contains(&s.id) {
            continue;
        }
        let e = spawn_ship(&mut commands, &mut sp, s, s.side == Side::Player);
        commands.entity(e).insert(ShipVis(s.id, s.stats.hull.id.clone()));
    }
}

/// The ship id used for the shipyard's display ship.
pub const SHOWROOM_SHIP: u64 = u64::MAX;

pub fn update_ship_fx(
    sim: Res<Sim>,
    mut mats: ResMut<Assets<crate::fx::ShieldMaterial>>,
    shields: Query<&ShieldVis>,
    city: Query<&CityShield>,
    mut plumes: Query<(&Plume, &mut Transform)>,
    mut plume_mats: ResMut<Assets<crate::fx::PlumeMaterial>>,
) {
    // Materials are only written when something changed: a write re-uploads the material
    // and rebuilds its bind group on the render thread.
    let hits_of = |list: &[(Vec3, f32)]| {
        let mut out = [Vec4::new(0.0, 0.0, 1.0, 1.0); crate::fx::SHIELD_HITS];
        for (slot, (dir, age)) in out.iter_mut().zip(list) {
            *slot = dir.extend(*age);
        }
        out
    };
    for cs in &city {
        let flash = (sim.city_flash / SHIELD_FLASH_TIME).max(0.0) * 0.06;
        let hits = hits_of(&sim.city_hits);
        if mats.get(&cs.0).is_some_and(|m| m.params.state.x != flash || m.params.hits != hits) {
            if let Some(m) = mats.get_mut(&cs.0) {
                m.params.state.x = flash;
                m.params.hits = hits;
            }
        }
    }
    let index: HashMap<u64, usize> = sim.ships.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    for sv in &shields {
        let Some(&i) = index.get(&sv.0) else { continue };
        let s = &sim.ships[i];
        let flash = (s.shield_flash / SHIELD_FLASH_TIME).max(0.0);
        // The whole shell lights up briefly on every impact, fading as it weakens.
        let strength = if s.stats.max_shield > 0.0 { (s.shield / s.stats.max_shield).clamp(0.0, 1.0) } else { 0.0 };
        let level = s.shield_level;
        let state_x = flash * 0.5 * s.shield_level.max(0.2) * (0.5 + strength * 0.5);
        let hits = hits_of(&s.shield_hits);
        let changed = mats.get(&sv.1).is_some_and(|m| m.params.color.w != level || m.params.state.x != state_x || m.params.hits != hits);
        if changed {
            if let Some(m) = mats.get_mut(&sv.1) {
                m.params.color.w = level;
                m.params.state.x = state_x;
                m.params.hits = hits;
            }
        }
    }
    for (pl, mut t) in &mut plumes {
        let Some(&i) = index.get(&pl.ship) else { continue };
        let s = &sim.ships[i];
        // Idling engines show a short glow; full thrust a long plume.
        let thrust = if s.alive { s.thrust_level.clamp(0.0, 1.0) } else { 0.0 };
        let length = pl.radius * (2.0 + thrust * 9.0);
        let width = pl.radius * (0.75 + thrust * 0.2);
        t.scale = Vec3::new(length, width, width);
        // Thrust in small steps, so a steady engine doesn't rewrite its material each frame.
        let thrust = (thrust * 40.0).round() / 40.0;
        if plume_mats.get(&pl.mat).is_some_and(|m| m.params.state.x != thrust) {
            if let Some(m) = plume_mats.get_mut(&pl.mat) {
                m.params.state.x = thrust;
            }
        }
    }
}

pub fn sync_particles(
    sim: Res<Sim>,
    art: Res<Art>,
    // Spark materials by colour and brightness, made as needed. Kept here rather than in
    // Art so this system doesn't lock Art and the other sync systems can run alongside it.
    mut spark_cache: Local<HashMap<(u8, u8, u8, u8), Handle<StandardMaterial>>>,
    mut puffs: Query<(&ParticleVis, &mut Transform, &mut Visibility, &mut MeshMaterial3d<crate::fx::PuffMaterial>, &mut bevy::render::mesh::MeshTag), (Without<ChunkVis>, Without<SparkVis>)>,
    mut chunks: Query<(&ChunkVis, &mut Transform, &mut Visibility), (Without<ParticleVis>, Without<SparkVis>)>,
    mut sparks: Query<(&SparkVis, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), (Without<ParticleVis>, Without<ChunkVis>)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    // Newest first, so when the pools run short it's the oldest that go undrawn.
    let (mut soft, mut hard, mut hot): (Vec<&Particle>, Vec<&Particle>, Vec<&Particle>) = (Vec::new(), Vec::new(), Vec::new());
    for p in sim.particles.iter().rev() {
        if p.debris > 0.0 {
            hard.push(p)
        } else if p.glow > 0.0 && p.size <= 6.0 {
            hot.push(p)
        } else {
            soft.push(p)
        }
    }
    // Sparks: small solid glowing balls, streaked along their flight when fast.
    for (sv, mut t, mut vis, mut mat) in &mut sparks {
        let Some(p) = hot.get(sv.0) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        vis.set_if_neq(Visibility::Visible);
        let fade = (p.life / 0.3).min(1.0);
        let size = (p.size * 0.5 * fade).max(0.05);
        t.translation = p.pos;
        let speed = p.vel.length();
        if speed > 40.0 {
            t.rotation = Quat::from_rotation_arc(Vec3::Z, p.vel / speed);
            t.scale = Vec3::new(size * 0.7, size * 0.7, size + speed * 0.018);
        } else {
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::splat(size);
        }
        let key = ((p.color[0] * 15.0) as u8, (p.color[1] * 15.0) as u8, (p.color[2] * 15.0) as u8, p.glow.round().min(8.0) as u8);
        let handle = spark_cache
            .entry(key)
            .or_insert_with(|| mats.add(glow_material([key.0 as f32 / 15.0, key.1 as f32 / 15.0, key.2 as f32 / 15.0], key.3 as f32 * 1.2)))
            .clone();
        if mat.0 != handle {
            mat.0 = handle;
        }
    }
    // Chunks and puffs are updated on all worker threads.
    chunks.par_iter_mut().for_each(|(cv, mut t, mut vis)| {
        let Some(p) = hard.get(cv.0) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            return;
        };
        vis.set_if_neq(Visibility::Visible);
        // A tumbling chunk of rock, lit like the asteroids.
        let age = p.life * p.debris;
        t.translation = p.pos;
        t.rotation = Quat::from_euler(EulerRot::XYZ, age, age * 0.7 + cv.0 as f32, age * 0.4);
        t.scale = Vec3::splat(p.size * (p.life / 0.5).min(1.0));
    });
    puffs.par_iter_mut().for_each(|(pv, mut t, mut vis, mut mat, mut tag_c)| {
        let Some(p) = soft.get(pv.0) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            return;
        };
        vis.set_if_neq(Visibility::Visible);
        let fade = (p.life / 0.4).min(1.0);
        let glowing = p.glow > 0.0;
        // Fire shrinks as it dies; smoke stays its size and thins out.
        let size = if glowing { (p.size * 0.5 * fade).max(0.05) } else { (p.size * 0.5).max(0.05) };
        t.translation = p.pos;
        // Fast sparks are drawn as streaks along their flight.
        let speed = p.vel.length();
        if glowing && speed > 40.0 {
            t.rotation = Quat::from_rotation_arc(Vec3::Z, p.vel / speed);
            t.scale = Vec3::new(size * 0.6, size * 0.6, size + speed * 0.02);
        } else {
            t.rotation = Quat::IDENTITY;
            t.scale = Vec3::splat(size);
        }
        // Colour (sRGB, 6 bits a channel) and strength (opacity for smoke, brightness for
        // fire) packed into the puff's tag; smoke and fire each share one material.
        let strength = if glowing { p.glow.min(8.0) * 1.1 * (0.3 + 0.7 * fade) } else { 0.6 * fade };
        let q = |v: f32| ((v.clamp(0.0, 1.0) * 63.0).round() as u32) & 63;
        let tag = q(p.color[0]) | (q(p.color[1]) << 6) | (q(p.color[2]) << 12) | ((((strength / 16.0).clamp(0.0, 1.0) * 16383.0).round() as u32) << 18);
        tag_c.set_if_neq(bevy::render::mesh::MeshTag(tag));
        let handle = if glowing { &art.puff_fire } else { &art.puff_smoke };
        if mat.0 != *handle {
            mat.0 = handle.clone();
        }
    });
}

/// Bullets in flight as glowing tracer streaks: long and thin along their flight, bright
/// enough for the bloom to give them a flare.
pub fn sync_tracers(sim: Res<Sim>, art: Res<Art>, mut q: Query<(&TracerVis, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>) {
    let live: Vec<&Bullet> = sim.bullets.iter().filter(|b| !b.dead).collect();
    q.par_iter_mut().for_each(|(tv, mut t, mut vis, mut mat)| {
        let Some(b) = live.get(tv.0) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            return;
        };
        vis.set_if_neq(Visibility::Visible);
        let speed = b.vel.length().max(1.0);
        let dir = b.vel / speed;
        let (length, width, which) = if b.kind == Kind::Plasma { (14.0, 3.2, 2) } else { ((speed * 0.025).clamp(8.0, 28.0), 0.9, if b.side == Side::Player { 0 } else { 1 }) };
        t.translation = b.pos - dir * length * 0.5;
        t.rotation = Quat::from_rotation_arc(Vec3::Z, dir);
        t.scale = Vec3::new(width, width, length * 0.5);
        if mat.0 != art.tracer_mats[which] {
            mat.0 = art.tracer_mats[which].clone();
        }
    });
}

/// A few point lights that follow the newest flashes (impacts, explosions).
#[derive(Component)]
pub struct FlashLight(pub usize);

pub fn update_flash_lights(sim: Res<Sim>, mut q: Query<(&FlashLight, &mut PointLight, &mut Transform)>) {
    let n = sim.flashes.len();
    for (fl, mut light, mut t) in &mut q {
        match sim.flashes.get(n.wrapping_sub(1 + fl.0)).filter(|_| fl.0 < n) {
            Some(f) => {
                let k = (f.life / f.max_life).clamp(0.0, 1.0);
                light.color = Color::srgb(f.color[0], f.color[1], f.color[2]);
                light.range = f.range;
                light.intensity = k * k * f.range * f.range * 120.0;
                t.translation = f.pos;
            }
            None => light.intensity = 0.0,
        }
    }
}

/// Tracers, beams and tractor lines as HDR gizmo lines.
pub fn draw_lines(sim: Res<Sim>, mut gizmos: Gizmos) {
    let hdr = |c: [f32; 3], k: f32| {
        let l = Color::srgb(c[0], c[1], c[2]).to_linear();
        Color::LinearRgba(LinearRgba::new(l.red * k, l.green * k, l.blue * k, 1.0))
    };
    for b in &sim.bullets {
        match b.kind {
            Kind::Plasma => {
                let d = b.vel.normalize_or_zero();
                gizmos.line(b.pos - d * 16.0, b.pos + d * 4.0, hdr([1.0, 0.6, 0.2], 10.0));
                gizmos.sphere(Isometry3d::from_translation(b.pos), 3.5, hdr([1.0, 0.8, 0.4], 12.0));
            }
            // Gun rounds are glowing tracer meshes (see sync_tracers).
            _ => {}
        }
    }
    for s in &sim.ships {
        for t in &s.turrets {
            if let Some((a, b)) = t.beam {
                let flicker = 0.8 + 0.2 * (sim.time * 60.0).sin();
                gizmos.line(a, b, hdr([0.6, 0.85, 1.0], 14.0 * flicker));
                let side = (b - a).cross(Vec3::Y).normalize_or(Vec3::X) * 0.8;
                gizmos.line(a + side, b + side, hdr([0.4, 0.6, 1.0], 5.0));
                gizmos.line(a - side, b - side, hdr([0.4, 0.6, 1.0], 5.0));
            }
        }
    }
    let p = sim.player();
    for o in sim.ores.iter().filter(|o| o.tractored) {
        gizmos.line(p.pos, o.pos, hdr([0.4, 0.9, 1.0], 1.2));
    }
}

pub fn update_gate_visuals(
    sim: Res<Sim>,
    time: Res<Time>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut spin: Query<(&mut GateSpin, &mut Transform, &GlobalTransform), (Without<Horizon>, Without<Kawoosh>)>,
    lamps: Query<&ChevronLamp>,
    mut horizon: Query<(&Horizon, &mut Transform, &mut Visibility), (Without<GateSpin>, Without<Kawoosh>)>,
    mut kawoosh: Query<(&Kawoosh, &mut Transform, &mut Visibility), (Without<GateSpin>, Without<Horizon>)>,
    mut horizon_mats: ResMut<Assets<crate::fx::HorizonMaterial>>,
    mut light: Query<&mut PointLight, With<GateLight>>,
) {
    let g = &sim.gate;
    for (mut ring, mut t, global) in &mut spin {
        match ring.base {
            None => t.rotation = Quat::from_rotation_z(g.spin),
            Some(base) => {
                if ring.axis.is_none() {
                    if *global == GlobalTransform::IDENTITY {
                        continue;
                    }
                    // The gate faces world Z; express that axis in the ring's own frame.
                    let (_, rotation, _) = global.to_scale_rotation_translation();
                    ring.axis = Some((rotation.inverse() * Vec3::Z).normalize());
                }
                t.rotation = base * Quat::from_axis_angle(ring.axis.unwrap(), g.spin);
            }
        }
    }
    // Chevron lamps: each flares up as it locks, then glows steadily.
    let now = g.clock;
    let lock_time = |index: usize| -> f32 {
        const ORDER: [usize; 7] = [1, 2, 3, 6, 7, 8, 0];
        match ORDER.iter().position(|&i| i == index) {
            Some(k) if k < 6 => g.chevron_times.get(k).copied().unwrap_or(0.0),
            Some(_) => g.lock_time,
            None => 0.0,
        }
    };
    for lamp in &lamps {
        let lit = g.chevron_lit(lamp.0);
        if let Some(m) = mats.get_mut(&lamp.1) {
            let flare = if lit && g.state == GateState::Dialing { (-(now - lock_time(lamp.0)).max(0.0) * 5.0).exp() * 30.0 } else { 0.0 };
            let k = if lit { 9.0 + flare } else { 0.12 };
            let c = Color::srgb(1.0, 0.42, 0.12).to_linear();
            m.base_color = Color::LinearRgba(LinearRgba::new(c.red * k, c.green * k, c.blue * k, 1.0));
        }
    }
    // How far the event horizon has formed, and how unsettled it is: it bursts into being
    // with the kawoosh, churns, then settles to a gentle ripple; when the gate shuts it
    // collapses into the centre.
    let open_k = match g.state {
        GateState::Opening => 0.0,
        GateState::Kawoosh => 1.0,
        GateState::Open => 1.0,
        GateState::Closing => (g.timer / 0.9).max(0.0).powf(0.7),
        _ => 0.0,
    };
    let unrest = match g.state {
        GateState::Kawoosh => 1.0,
        GateState::Open => (1.0 - (38.0 - g.timer) / 1.2).clamp(0.0, 1.0) * 0.5 + 0.05,
        GateState::Closing => 0.6,
        _ => 0.0,
    };
    for (h, mut t, mut vis) in &mut horizon {
        *vis = if open_k > 0.0 { Visibility::Visible } else { Visibility::Hidden };
        t.scale = Vec3::splat(open_k.max(0.01));
        t.rotation = Quat::IDENTITY;
        if let Some(m) = horizon_mats.get_mut(&h.0) {
            let shimmer = 1.0 + 0.06 * (time.elapsed_secs() * 1.7).sin();
            m.params.mode = Vec4::new(0.0, 1.0 * shimmer, unrest, 1.0);
        }
    }
    // The kawoosh: bursts out to full length in a quarter of a second, boils, then is
    // sucked back into the puddle.
    for (k, mut t, mut vis) in &mut kawoosh {
        if g.state == GateState::Kawoosh {
            let u = g.kawoosh;
            let reach = if u < 0.22 { (u / 0.22).powf(0.6) } else if u < 0.45 { 1.0 + 0.05 * ((u - 0.22) * 40.0).sin() } else { (1.0 - (u - 0.45) / 0.55).max(0.0).powf(1.6) };
            let width = 0.95 - 0.15 * (1.0 - reach);
            let (size, turn) = (k.1.abs(), k.1.signum());
            let long = if k.1 < 0.0 { 1.25 } else { 1.0 };
            *vis = Visibility::Visible;
            t.translation = Vec3::ZERO;
            t.rotation = Quat::from_rotation_z(time.elapsed_secs() * 2.4 * turn);
            t.scale = Vec3::new(GATE_INNER * width * size, GATE_INNER * width * size, (GATE_INNER * 3.0 * reach * long).max(0.5));
            if let Some(m) = horizon_mats.get_mut(&k.0) {
                m.params.mode = Vec4::new(1.0, 0.62, 1.0, 1.0);
            }
        } else {
            *vis = Visibility::Hidden;
        }
    }
    for mut l in &mut light {
        l.intensity = open_k * 3.0e7;
    }
}

/// Chase camera with mouse-wheel zoom; orbits the wreck after the player dies.
pub fn update_camera(
    sim: Res<Sim>,
    time: Res<Time>,
    scroll: Res<AccumulatedMouseScroll>,
    mut rig: ResMut<CameraRig>,
    mut cam: Query<&mut Transform, (With<MainCamera>, Without<Sky>)>,
    mut sky: Query<&mut Transform, (With<Sky>, Without<MainCamera>)>,
) {
    let dt = time.delta_secs().min(0.05);
    if scroll.delta.y != 0.0 {
        rig.zoom_target = (rig.zoom_target * (1.0 - scroll.delta.y.clamp(-2.0, 2.0) * 0.04)).clamp(0.35, 12.0);
    }
    // Glide to the wanted distance instead of jumping a step per wheel notch.
    rig.zoom += (rig.zoom_target - rig.zoom) * (1.0 - (-dt * 4.0).exp());
    let Ok(mut t) = cam.single_mut() else { return };
    let p = sim.player();
    // In the wormhole / hyperspace the camera moves far away from the scenery so only the
    // tunnel (which follows the camera) is visible.
    let in_tunnel = matches!(sim.transition, Some(Transition::Gate { .. }) | Some(Transition::Hyper { phase: 1, .. }));
    if in_tunnel {
        t.translation = Vec3::new(0.0, 250_000.0, 0.0);
        t.rotation = rig.rot;
        for mut s in &mut sky {
            s.translation = t.translation;
        }
        return;
    }
    // Hyperspace jump: cut to a camera off to the side, behind and above the ship, with the
    // window opening further ahead; it drifts slowly while the ship flies into the vortex.
    if let Some(Transition::Hyper { phase: 0, t: tw, window, from, .. }) = &sim.transition {
        // Jumping in, as on screen: the camera holds close behind and beside the ship, the
        // window far ahead, and watches it fly away into it.
        let d = *window - *from;
        let len = d.length().max(1.0);
        let fwd = d / len;
        let side = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
        let up = side.cross(fwd).normalize_or(Vec3::Y);
        let r = p.radius() + 8.0;
        let _ = tw;
        let pos = *from - fwd * r * 2.6 + side * r * 1.5 + up * r * 0.7;
        let target = if p.hidden { *window } else { p.pos };
        let look = target.lerp(*window, 0.3);
        t.translation = pos;
        t.look_at(look, up);
        rig.rot = t.rotation;
        for mut s in &mut sky {
            s.translation = t.translation;
        }
        return;
    }
    if let Some((at, toward, size, age)) = sim.exit_window.filter(|w| w.3 < 2.4 && sim.transition.is_none() && p.alive) {
        // Arriving: the camera waits ahead of the exit window, looking back at it, and
        // the ship bursts out of the ring and sweeps past.
        let side = toward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::Z);
        let up = side.cross(toward).normalize_or(Vec3::Y);
        let r = p.radius() + 20.0;
        let pos = at + toward * (size * 1.6 + r * 4.0) + side * r * 1.8 + up * r * 0.9;
        let look = p.pos.lerp(at, (0.6 - age * 0.3).max(0.0));
        t.translation = pos;
        t.look_at(look, up);
        rig.rot = t.rotation;
        for mut s in &mut sky {
            s.translation = t.translation;
        }
        return;
    }
    let base = (p.radius() * 3.0 + 45.0) * rig.zoom * if rig.far_view { 2.5 } else { 1.0 };
    if !p.alive {
        rig.orbit += dt * 0.25;
        let pos = p.pos + Vec3::new(rig.orbit.cos(), 0.4, rig.orbit.sin()) * base * 2.0;
        t.translation = t.translation.lerp(pos, (dt * 2.0).min(1.0));
        t.look_at(p.pos, Vec3::Y);
    } else {
        // Behind the ship, swung round it by the mouse.
        let want = p.rot * Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_y(rig.yaw) * Quat::from_rotation_x(rig.pitch);
        let k = 1.0 - (-dt * 10.0).exp();
        rig.rot = rig.rot.slerp(want, k).normalize();
        let offset = rig.rot * Vec3::new(0.0, base * 0.3, base);
        t.translation = p.pos + offset;
        t.rotation = rig.rot;
        // Look slightly above the ship so the crosshair area stays clear.
        let ahead = p.pos + rig.rot * Vec3::new(0.0, base * 0.18, -base * 0.6);
        let up = rig.rot * Vec3::Y;
        t.look_at(ahead, up);
    }
    for mut s in &mut sky {
        s.translation = t.translation;
    }
}

pub fn update_tunnel(
    sim: Res<Sim>,
    cam: Query<&Transform, (With<MainCamera>, Without<Tunnel>, Without<HyperWindow>)>,
    mut tunnel: Query<(&mut Transform, &mut Visibility), (With<Tunnel>, Without<HyperWindow>)>,
    walls: Query<&TunnelWall>,
    mut windows: Query<(&HyperWindow, &mut Transform, &mut Visibility), Without<Tunnel>>,
    mut mats: ResMut<Assets<crate::fx::TravelMaterial>>,
) {
    let Ok(cam) = cam.single() else { return };
    // In transit: which effect, and how far through it (for fading in and out).
    let transit = match &sim.transition {
        Some(Transition::Gate { t, .. }) => Some((crate::fx::TRAVEL_WORMHOLE, *t, 3.4)),
        Some(Transition::Hyper { phase: 1, t, duration, .. }) => Some((crate::fx::TRAVEL_HYPERSPACE, *t, *duration)),
        _ => None,
    };
    if let Ok((mut t, mut vis)) = tunnel.single_mut() {
        *vis = if transit.is_some() { Visibility::Visible } else { Visibility::Hidden };
        if transit.is_some() {
            *t = Transform::from_translation(cam.translation).with_rotation(cam.rotation);
        }
    }
    if let Some((mode, t, duration)) = transit {
        // Bright flash on entry, steady in transit, flash again on the way out.
        let fade_in = (t / 0.35).min(1.0);
        let fade_out = ((duration - t) / 0.35).clamp(0.0, 1.0);
        let flash = (1.0 - t / 0.5).max(0.0) * 2.0 + (1.0 - (duration - t) / 0.4).max(0.0) * 2.0;
        for w in &walls {
            if let Some(m) = mats.get_mut(&w.0) {
                m.params.mode = Vec4::new(mode, fade_in * fade_out + flash, 1.0, 1.0);
            }
        }
    }
    let player = sim.player();
    for (w, mut t, mut vis) in &mut windows {
        // (position, facing toward the ship's path, size, how open, brightness)
        let state = if w.0 {
            sim.exit_window.map(|(at, toward, size, age)| {
                // A burst as the ship bursts out, then the ring of smoke spreads and thins.
                let open = (age / 0.25).min(1.0) * (1.0 - ((age - 2.4) / 1.0).clamp(0.0, 1.0));
                let ring = ((age - 0.45) / 0.7).clamp(0.0, 1.0);
                (at, -toward, size, open, 1.0 + (1.0 - age / 0.4).max(0.0) * 2.0, ring)
            })
        } else {
            match &sim.transition {
                Some(Transition::Hyper { phase: 0, t: tw, window: at, .. }) => {
                    let toward = (*at - player.pos).normalize_or(player.forward());
                    let size = player.radius() * 11.0 + 680.0;
                    let open = (tw / 1.6).min(1.0);
                    // Brighter and brighter as the ship closes in.
                    let near = (tw - HYPER_ARC_START - HYPER_ARC_TIME * 0.6).min(HYPER_ARC_TIME * 0.4).max(0.0);
                    // After the ship is through: the ring of smoke.
                    let ring = ((tw - HYPER_ARC_START - HYPER_ARC_TIME) / HYPER_RING_TIME).clamp(0.0, 1.0);
                    Some((*at, toward, size, open * open * (3.0 - 2.0 * open), 2.0 + near * 1.8, ring))
                }
                _ => None,
            }
        };
        match state {
            Some((at, facing, size, open, bright, ring)) if open > 0.01 => {
                *vis = Visibility::Visible;
                // A glowing burst, always turned to face the camera and much bigger than the
                // ship, in three layers going back into the window for depth.
                let _ = facing;
                let to_cam = (cam.translation - at).normalize_or(Vec3::Z);
                let layer = w.2 as f32;
                let depth = size * 0.35 * layer;
                let scale = size * 1.9 * (0.35 + 0.65 * open) * (1.0 - layer * 0.22) * (1.0 + ring * 0.6);
                let roll = Quat::from_axis_angle(to_cam, layer * 1.9);
                *t = Transform::from_translation(at - to_cam * depth).with_rotation(roll * Quat::from_rotation_arc(Vec3::Z, to_cam)).with_scale(Vec3::splat(scale));
                if let Some(m) = mats.get_mut(&w.1) {
                    let rate = m.params.mode.z;
                    m.params.mode = Vec4::new(crate::fx::TRAVEL_WINDOW + ring, bright * (1.0 - layer * 0.25), rate, open);
                }
            }
            _ => *vis = Visibility::Hidden,
        }
    }
}

/// Removes everything mirrored from the simulation (used when leaving flight).
pub fn clear_world(
    mut commands: Commands,
    q: Query<Entity, Or<(With<RockVis>, With<ShipVis>, With<OreVis>, With<MissileVis>, With<SystemVis>)>>,
    mut particles: Query<&mut Visibility, Or<(With<ParticleVis>, With<ChunkVis>, With<SparkVis>)>>,
) {
    for e in &q {
        commands.entity(e).despawn();
    }
    for mut v in &mut particles {
        *v = Visibility::Hidden;
    }
}
