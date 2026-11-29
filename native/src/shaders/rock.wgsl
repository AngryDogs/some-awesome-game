// Asteroid surface: layered rock colour, impact craters with raised rims, a network of
// cracks, fine grit, and glowing veins of the asteroid's ore. All in the rock's own frame
// (the rock's scale is its radius, so features scale with the rock).

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
}
#import game::common::{fbm3, noise3, voronoi3, hash31, object_position, bump_normal}

struct RockParams {
    base: vec4<f32>,   // rgb: rock colour, a: roughness
    ore: vec4<f32>,    // rgb: ore colour, a: how much of the rock is ore (0..1)
    extra: vec4<f32>,  // x: ore glow, y: crater amount, z: crack amount, w: unused
}
@group(2) @binding(100) var<uniform> rock: RockParams;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let world = in.world_position.xyz;
    let m = get_world_from_local(in.instance_index);
    // Each rock gets its own pattern from where it was placed.
    let seed = hash31(floor(m[3].xyz / 37.0)) * 50.0;
    let p = object_position(in.instance_index, world) + seed;
    let radius = length(m[0].xyz);

    // Rock colour: broad mottling plus faint strata.
    let mottle = fbm3(p * 2.2);
    let strata = sin(dot(p, vec3<f32>(0.3, 1.0, 0.2)) * 14.0 + mottle * 6.0) * 0.5 + 0.5;
    var color = rock.base.rgb * mix(0.55, 1.25, mottle) * mix(0.92, 1.05, strata);

    // Craters: bowls with a raised rim around cellular feature points.
    let cell = voronoi3(p * 2.6);
    let r = 0.22 + cell.z * 0.22;
    let t = cell.x / r;
    let bowl = select(0.0, -(1.0 - t * t), t < 1.0);
    let rim = exp(-pow((t - 1.0) / 0.18, 2.0)) * 0.35;
    let crater = (bowl + rim) * rock.extra.y * step(0.35, cell.z);
    color *= 1.0 + bowl * 0.25 * rock.extra.y;

    // Cracks along the edges of a finer cell pattern.
    let fine = voronoi3(p * 6.5 + 13.0);
    let crack = (1.0 - smoothstep(0.0, 0.05, fine.y - fine.x)) * smoothstep(0.35, 0.6, noise3(p * 3.0)) * rock.extra.z;
    color *= 1.0 - crack * 0.55;

    // Fine grit, in world units so small and large rocks look equally gritty up close.
    let grit = noise3(p * radius * 0.35) * 0.6 + noise3(p * radius * 1.1) * 0.4;

    // Ore veins: thin ridges of a warped noise field.
    let warp = fbm3(p * 1.4 + 5.0);
    let ridge = 1.0 - abs(fbm3(p * 2.0 + warp * 1.5) * 2.0 - 1.0);
    let vein = smoothstep(0.9, 0.97, ridge) * rock.ore.a;
    let speck = step(0.985, noise3(p * 18.0)) * rock.ore.a;
    let ore = max(vein, speck);
    color = mix(color, rock.ore.rgb, ore);
#ifdef VERTEX_COLORS
    // Freshly broken faces (where chunks were cut out) are marked darker.
    color *= in.color.rgb;
#endif

    pbr_input.material.base_color = vec4<f32>(color, 1.0);
    pbr_input.material.perceptual_roughness = clamp(rock.base.a - ore * 0.45, 0.2, 1.0);
    pbr_input.material.metallic = ore * 0.6;
    // Alpha 0: not dimmed by the camera exposure.
    pbr_input.material.emissive = vec4<f32>(rock.ore.rgb * ore * rock.extra.x, 0.0);

    let height = crater * 1.2 - crack * 0.8 + grit * 0.25 + vein * 0.2;
    pbr_input.N = bump_normal(pbr_input.N, world, height, 0.9);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
