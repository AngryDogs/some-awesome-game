//! The game's own surface and effect shaders (src/shaders/*.wgsl, embedded in the program):
//! procedural hull plating, asteroid rock, energy shields and the hyperspace / wormhole
//! effects.

// The ShaderType derive generates per-field `check` functions that the compiler reports as unused.
#![allow(dead_code)]

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderRef, ShaderType, SpecializedMeshPipelineError};

const HULL_SHADER: &str = "embedded://some_awesome_game/shaders/hull.wgsl";
const ROCK_SHADER: &str = "embedded://some_awesome_game/shaders/rock.wgsl";
const SHIELD_SHADER: &str = "embedded://some_awesome_game/shaders/shield.wgsl";
const TRAVEL_SHADER: &str = "embedded://some_awesome_game/shaders/travel.wgsl";
const HORIZON_SHADER: &str = "embedded://some_awesome_game/shaders/horizon.wgsl";
const PLUME_SHADER: &str = "embedded://some_awesome_game/shaders/plume.wgsl";
const PUFF_SHADER: &str = "embedded://some_awesome_game/shaders/puff.wgsl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shaders/common.wgsl");
    embedded_asset!(app, "shaders/hull.wgsl");
    embedded_asset!(app, "shaders/rock.wgsl");
    embedded_asset!(app, "shaders/shield.wgsl");
    embedded_asset!(app, "shaders/travel.wgsl");
    embedded_asset!(app, "shaders/horizon.wgsl");
    embedded_asset!(app, "shaders/plume.wgsl");
    embedded_asset!(app, "shaders/puff.wgsl");
    app.add_plugins((
        MaterialPlugin::<HullMaterial>::default(),
        MaterialPlugin::<RockMaterial>::default(),
        MaterialPlugin::<ShieldMaterial>::default(),
        MaterialPlugin::<TravelMaterial>::default(),
        // Its vertex shader moves the surface, so it stays out of the depth prepass (which
        // would draw the flat disc and hide the bowl behind it).
        MaterialPlugin::<HorizonMaterial> { prepass_enabled: false, ..default() },
        MaterialPlugin::<PlumeMaterial>::default(),
        MaterialPlugin::<PuffMaterial>::default(),
    ))
    .add_systems(PreStartup, load_common);
}

/// The shared helper module must stay loaded for `#import game::common` to resolve.
#[derive(Resource)]
struct CommonShader(#[allow(dead_code)] Handle<Shader>);

fn load_common(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(CommonShader(assets.load("embedded://some_awesome_game/shaders/common.wgsl")));
}

// ------------------------------------------------------------ hull plating

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct HullParams {
    /// rgb: main paint, a: roughness
    pub base: Vec4,
    /// rgb: armour band paint, a: metallic
    pub accent: Vec4,
    /// rgb: window light colour, a: window density (0 = none)
    pub lights: Vec4,
    /// x: plate size (world units), y: style (0 Tau'ri, 1 Ancient), z: seam depth, w: seed
    pub shape: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct HullExt {
    #[uniform(100)]
    pub params: HullParams,
}

impl MaterialExtension for HullExt {
    fn fragment_shader() -> ShaderRef {
        HULL_SHADER.into()
    }
}

pub type HullMaterial = ExtendedMaterial<StandardMaterial, HullExt>;

pub fn hull_material(params: HullParams) -> HullMaterial {
    HullMaterial {
        base: StandardMaterial { base_color: Color::WHITE, metallic: params.accent.w, perceptual_roughness: params.base.w, ..default() },
        extension: HullExt { params },
    }
}

// ------------------------------------------------------------ asteroids

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct RockParams {
    /// rgb: rock colour, a: roughness
    pub base: Vec4,
    /// rgb: ore colour, a: ore amount
    pub ore: Vec4,
    /// x: ore glow, y: craters, z: cracks
    pub extra: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct RockExt {
    #[uniform(100)]
    pub params: RockParams,
}

impl MaterialExtension for RockExt {
    fn fragment_shader() -> ShaderRef {
        ROCK_SHADER.into()
    }
}

pub type RockMaterial = ExtendedMaterial<StandardMaterial, RockExt>;

pub fn rock_material(params: RockParams) -> RockMaterial {
    RockMaterial {
        base: StandardMaterial { base_color: Color::WHITE, perceptual_roughness: params.base.w, ..default() },
        extension: RockExt { params },
    }
}

// ------------------------------------------------------------ shields

pub const SHIELD_HITS: usize = 6;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct ShieldParams {
    /// rgb: colour, a: shield level
    pub color: Vec4,
    /// x: flash, y: idle brightness, z: edge brightness, w: sparkle
    pub state: Vec4,
    /// xyz: direction of a recent hit on the unit shell, w: age 0..1 (1 = unused)
    pub hits: [Vec4; SHIELD_HITS],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ShieldMaterial {
    #[uniform(0)]
    pub params: ShieldParams,
}

impl ShieldMaterial {
    pub fn new(color: [f32; 3], base: f32, edge: f32, sparkle: f32) -> Self {
        let l = Color::srgb(color[0], color[1], color[2]).to_linear();
        ShieldMaterial {
            params: ShieldParams {
                color: Vec4::new(l.red, l.green, l.blue, 0.0),
                state: Vec4::new(0.0, base, edge, sparkle),
                hits: [Vec4::new(0.0, 0.0, 1.0, 1.0); SHIELD_HITS],
            },
        }
    }
}

impl Material for ShieldMaterial {
    fn fragment_shader() -> ShaderRef {
        SHIELD_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

// ------------------------------------------------------------ engine plumes

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct PlumeParams {
    /// rgb: exhaust colour, a: brightness
    pub color: Vec4,
    /// x: thrust 0..1, y: seed, z: length factor
    pub state: Vec4,
}

/// A soft, turbulent exhaust plume (see shaders/plume.wgsl), drawn additively on a cone
/// that streams back from a nozzle.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PlumeMaterial {
    #[uniform(0)]
    pub params: PlumeParams,
}

impl Material for PlumeMaterial {
    fn fragment_shader() -> ShaderRef {
        PLUME_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The plume's cone: radius 1 at the nozzle (x = 0), streaming back along -X for one unit
/// and narrowing; uv.x goes round, uv.y from the nozzle (0) to the tail (1).
pub fn plume_mesh(around: u32, along: u32) -> Mesh {
    let mut pos = Vec::new();
    let mut normal = Vec::new();
    let mut uv = Vec::new();
    for j in 0..=along {
        let v = j as f32 / along as f32;
        // Swells a little just behind the nozzle, then tapers.
        let r = (1.0 + 0.25 * (v * 3.5).min(1.0) - 0.95 * v * v).max(0.05);
        for i in 0..=around {
            let u = i as f32 / around as f32;
            let a = u * std::f32::consts::TAU;
            pos.push([-v, a.cos() * r, a.sin() * r]);
            normal.push([0.0, a.cos(), a.sin()]);
            uv.push([u, v]);
        }
    }
    let mut idx = Vec::new();
    let row = around + 1;
    for j in 0..along {
        for i in 0..around {
            let a = j * row + i;
            let b = a + row;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

// ------------------------------------------------------------ smoke and fire puffs

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct PuffParams {
    /// rgb: colour, a: opacity (smoke) or brightness (fire)
    pub color: Vec4,
    /// x: 1 for glowing fire / sparks (drawn additively), 0 for smoke
    pub mode: Vec4,
}

/// A soft round puff for particles (see shaders/puff.wgsl): smoke lit by the sun with
/// ragged, see-through edges, or glowing fire that is brightest at its heart.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PuffMaterial {
    #[uniform(0)]
    pub params: PuffParams,
}

impl Material for PuffMaterial {
    fn fragment_shader() -> ShaderRef {
        PUFF_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.params.mode.x > 0.5 { AlphaMode::Add } else { AlphaMode::Blend }
    }
}

// ------------------------------------------------------------ hyperspace / wormhole

pub const TRAVEL_HYPERSPACE: f32 = 0.0;
pub const TRAVEL_WORMHOLE: f32 = 1.0;
pub const TRAVEL_WINDOW: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct TravelParams {
    /// x: mode, y: intensity, z: speed, w: how open (window)
    pub mode: Vec4,
    /// x: 1 for full detail (the front layer of a hyperspace window: lightning and fine
    /// veins), 0 for the cheaper glow-and-smoke layers behind it.
    pub extra: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TravelMaterial {
    #[uniform(0)]
    pub params: TravelParams,
}

impl Material for TravelMaterial {
    fn fragment_shader() -> ShaderRef {
        TRAVEL_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

// ------------------------------------------------------------ Stargate event horizon

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct HorizonParams {
    /// x: mode (0 puddle, 1 kawoosh), y: brightness, z: forming / unstable 0..1, w: fade
    pub mode: Vec4,
    /// x: radius of the opening, y: depth of the bowl, z: wave height (all in mesh units)
    pub shape: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct HorizonMaterial {
    #[uniform(0)]
    pub params: HorizonParams,
    /// The kawoosh is drawn additively; the puddle is solid.
    pub additive: bool,
}

impl Material for HorizonMaterial {
    fn vertex_shader() -> ShaderRef {
        HORIZON_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        HORIZON_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.additive { AlphaMode::Add } else { AlphaMode::Opaque }
    }
    fn specialize(
        _pipeline: &MaterialPipeline<Self>,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// A disc in the XY plane facing +Z, finely divided in rings so its surface can ripple.
/// uv: (0.5, 0.5) at the centre, the rim on the unit circle around it.
pub fn disc_mesh(radius: f32, rings: u32, segments: u32) -> Mesh {
    let mut pos = vec![[0.0, 0.0, 0.0]];
    let mut uv = vec![[0.5, 0.5]];
    for j in 1..=rings {
        let r = j as f32 / rings as f32;
        for i in 0..segments {
            let a = i as f32 / segments as f32 * std::f32::consts::TAU;
            pos.push([a.cos() * r * radius, a.sin() * r * radius, 0.0]);
            uv.push([0.5 + 0.5 * a.cos() * r, 0.5 + 0.5 * a.sin() * r]);
        }
    }
    let mut idx = Vec::new();
    for i in 0..segments {
        idx.extend_from_slice(&[0, 1 + i, 1 + (i + 1) % segments]);
    }
    for j in 1..rings {
        let a0 = 1 + (j - 1) * segments;
        let b0 = 1 + j * segments;
        for i in 0..segments {
            let (a, a1) = (a0 + i, a0 + (i + 1) % segments);
            let (b, b1) = (b0 + i, b0 + (i + 1) % segments);
            idx.extend_from_slice(&[a, b, b1, a, b1, a1]);
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// The kawoosh: a fat, blunt-ended body along +Z from the gate plane (z = 0) to its front
/// (z = 1), radius about 1, with a lumpy, billowing outline like the on-screen burst.
/// uv.x goes around, uv.y from base to front.
pub fn kawoosh_mesh(around: u32, along: u32) -> Mesh {
    let hash = |a: u32, b: u32| -> f32 {
        let mut h = a.wrapping_mul(374761393) ^ b.wrapping_mul(668265263);
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        (h ^ (h >> 16)) as f32 / u32::MAX as f32
    };
    // Smooth bumps: interpolated random values on a coarse grid around and along.
    let bumps = |u: f32, v: f32| -> f32 {
        let (gu, gv) = (u * 9.0, v * 6.0);
        let (iu, iv) = (gu.floor(), gv.floor());
        let (fu, fv) = (gu - iu, gv - iv);
        let (su, sv) = (fu * fu * (3.0 - 2.0 * fu), fv * fv * (3.0 - 2.0 * fv));
        let at = |du: f32, dv: f32| hash(((iu + du) as u32) % 9, (iv + dv) as u32);
        let a = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * su;
        let b = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * su;
        a + (b - a) * sv
    };
    let mut pos = Vec::new();
    let mut uv = Vec::new();
    for j in 0..=along {
        let v = j as f32 / along as f32;
        // Bulging out in the middle like a bursting bubble of water, with a rounded, blunt
        // front.
        let body = (1.0 - v.powf(4.0)).max(0.0).powf(0.4) * (0.82 + 0.38 * (v * std::f32::consts::PI).sin());
        for i in 0..=around {
            let u = i as f32 / around as f32;
            let a = u * std::f32::consts::TAU;
            let r = body * (0.88 + 0.3 * bumps(u, v));
            let z = v * (1.0 + 0.06 * (bumps(u + 0.37, v) - 0.5));
            pos.push([a.cos() * r, a.sin() * r, z]);
            uv.push([u, v]);
        }
    }
    let mut idx = Vec::new();
    let row = around + 1;
    for j in 0..along {
        for i in 0..around {
            let a = j * row + i;
            let b = a + row;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    mesh
}

/// An open tube from z = 0 to z = -length, seen from inside. uv.x goes around (0..1),
/// uv.y along (0 at the near end, 1 at the far end).
pub fn tube_mesh(radius: f32, length: f32, around: u32, along: u32) -> Mesh {
    let mut pos = Vec::new();
    let mut normal = Vec::new();
    let mut uv = Vec::new();
    for j in 0..=along {
        let v = j as f32 / along as f32;
        for i in 0..=around {
            let u = i as f32 / around as f32;
            let a = u * std::f32::consts::TAU;
            pos.push([a.cos() * radius, a.sin() * radius, -v * length]);
            normal.push([-a.cos(), -a.sin(), 0.0]);
            uv.push([u, v]);
        }
    }
    let mut idx = Vec::new();
    let row = around + 1;
    for j in 0..along {
        for i in 0..around {
            let a = j * row + i;
            let b = a + row;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}
