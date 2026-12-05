//! 固定8×8布局，容量变化不靠隐藏对象、拆Renderer或换目录规避。
use super::*;
use crate::production::RenderMaterialSurface;
pub(super) struct Fixture {
    pub actual: CanvasSceneSnapshot,
    pub reference: CanvasSceneSnapshot,
    pub assets: RenderAssetSnapshot,
    pub programs: Vec<programs::Program>,
    pub compilation_ns: u128,
}
pub(super) fn input(count: usize, expanded: bool) -> Fixture {
    let start = web_time::Instant::now();
    let programs = (0..count)
        .map(|index| programs::compile(index, expanded))
        .collect::<Vec<_>>();
    let compilation_ns = start.elapsed().as_nanos();
    let (mut actual, mut assets) = base::scene_assets();
    actual.environment.mode = EnvironmentMode::Disabled;
    actual.lights.clear();
    let original = actual.objects[0].clone();
    actual.objects.clear();
    assets.textures.clear();
    assets.materials.clear();
    let (control, _, control_assets) = super::super::super::terrain::control::fixture::input(
        Some([255, 0, 0, 255]),
        [1.0, 0.0, 0.0],
        false,
        false,
    );
    assets.meshes.extend(control_assets.meshes);
    assets.terrain_grids.extend(control_assets.terrain_grids);
    assets
        .terrain_controls
        .extend(control_assets.terrain_controls);
    let mut white = support::texture("capacity-white", false, 1, vec![255; 4]);
    white.mip_provenance =
        Some(xor_asset::TextureMipProvenance::v1(xor_asset::TextureMipRecipe::LinearData).unwrap());
    assets.textures.push(white);
    let mut reference = actual.clone();
    for (index, program) in programs.iter().enumerate() {
        let key = format!("capacity-material-{index}");
        assets.materials.push(support::material(
            &key,
            RenderMaterialSurface {
                emissive_strength: 1.0,
                roughness: if expanded && index == 6 {
                    programs::roughness(index)
                } else {
                    RenderMaterialSurface::default().roughness
                },
                ..Default::default()
            },
            if program.value.texture_mask() != 0 {
                RenderMaterialTextures {
                    clearcoat: Some(xor_asset::MaterialClearcoatTextures {
                        factor: Some("capacity-white".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            } else {
                Default::default()
            },
            program.value.clone(),
        ));
        let mut object = if index == 0 {
            control.objects[0].clone()
        } else {
            original.clone()
        };
        if index != 0 {
            object.id = format!("capacity-object-{index}");
        }
        object.position = [
            (index % 8) as f32 * 0.62 - 2.17,
            1.05 - (index / 8) as f32 * 0.30,
            0.0,
        ];
        object.scale = if index == 0 {
            [0.24, 1.0, 0.10]
        } else {
            [0.24, 0.10, 1.0]
        };
        if index == 0 {
            object.rotation_degrees = [90.0, 0.0, 0.0];
        }
        if index == 7 {
            object.wind = Some(crate::canvas_scene::CanvasWindParameters {
                enabled: true,
                direction: [1.0, 0.0],
                amplitude: 0.25,
                root_height: -10.0,
                bend_height: 1.0,
                frequency_hz: 1.0,
                phase_radians: 0.0,
            });
        }
        object.material = Default::default();
        support::bind(&mut object, &key);
        let mut oracle = object.clone();
        oracle.material = Default::default();
        oracle.material.inline_surface = RenderMaterialSurface {
            emissive_color: programs::color(index),
            emissive_strength: 1.0,
            roughness: programs::roughness(index),
            ..Default::default()
        };
        actual.objects.push(object);
        reference.objects.push(oracle);
    }
    let mut binding = control.terrain_bindings[0].clone();
    binding.object_id = actual.objects[0].id.clone();
    actual.terrain_bindings.push(binding.clone());
    binding.control_map = None;
    reference.terrain_bindings.push(binding);
    crate::canvas_scene::validate_terrain_directory(&actual).unwrap();
    crate::canvas_scene::validate_terrain_directory(&reference).unwrap();
    Fixture {
        actual,
        reference,
        assets,
        programs,
        compilation_ns,
    }
}
pub(super) fn renderer(context: &Arc<xor_gpu::GpuContext>, f: &Fixture) -> WgpuCanvasRenderer {
    let mut renderer = super::super::super::fixture::renderer(
        context,
        0,
        SceneMsaaMode::Disabled,
        4096,
        &f.actual,
        &f.assets,
    );
    renderer.set_simulation_time_seconds(0.25).unwrap();
    renderer
}
