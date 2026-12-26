//! 验证诊断沿原完整生成器、真实导数与LOD接点，拒绝缺失语义而非猜节点。
use super::*;
use crate::canvas_wgpu::scene::material_programs::AuthorProgramDirectory;
use std::sync::Arc;

fn directory() -> Arc<AuthorProgramDirectory> {
    let recipe = xor_asset::TerrainMaterialRecipe {
        version: 2,
        terrain_sampling: Default::default(),
        color_variation: None,
        layers: std::array::from_fn(|i| xor_asset::TerrainMaterialLayer {
            name: format!("layer{i}"),
            base_color: "asset:0000000000000001".into(),
            normal: "asset:0000000000000002".into(),
            arm: "asset:0000000000000003".into(),
        }),
        tile_size: 1024,
        gutter: 32,
        meters_per_tile: [2., 3., 4.],
        slope: [0.035, 0.16],
        height: [125., 235.],
        macro_scale: 140.,
        micro_height: Some(xor_asset::TerrainMaterialMicroHeight {
            sources: std::array::from_fn(|_| "asset:0000000000000004".into()),
            strength: 0.75,
            transition: 0.18,
        }),
    };
    let graph =
        xor_asset::shared_material_graph_program(Arc::new(recipe.graph().unwrap())).unwrap();
    AuthorProgramDirectory::from_programs([xor_asset::CompiledMaterialProgram::from_graph(graph)])
        .unwrap()
}

#[test]
fn terrain_material_probe_uses_original_fine_binding_and_observes_actual_lod() {
    let directory = directory();
    for storage in [false, true] {
        for quality in [
            crate::production::SpecularAaMode::Disabled,
            crate::production::SpecularAaMode::GeometricAndTexture,
            crate::production::SpecularAaMode::TextureFootprint,
        ] {
            let original = crate::canvas_wgpu::scene::pipeline::shader_source_with_material_quality(
                storage, true, true, quality,
            );
            let source = shader_one(&directory.programs()[0], storage, original).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
            assert!(module
                .entry_points
                .iter()
                .any(|e| e.name == "fs_material_probe"));
            let input = module
                .types
                .iter()
                .find(|(_, ty)| ty.name.as_deref() == Some("MaterialProbeInput"))
                .unwrap()
                .1;
            assert!(matches!(
                input.inner,
                wgpu::naga::TypeInner::Struct { span: 1040, .. }
            ));
            assert!(!source.contains("sample.normal"));
            for layer in 0..3 {
                for axis in ["x", "y", "z"] {
                    assert_eq!(
                        source
                            .matches(&format!("probe_lods[{layer}].{axis}=lod;"))
                            .count(),
                        1
                    );
                }
                assert_eq!(
                    source
                        .matches(&format!("probe_lods[{layer}].w=footprint;"))
                        .count(),
                    1
                );
            }
            assert!(
                source.contains("ag_terrain_frame(input.uv.xy,input.world_position,input.normal)")
            );
            assert!(source.contains("normalize(terrain_frame.base)"));
            assert!(source.contains("let ag_observe_layers=true;"));
            assert!(source.contains("terrain_material_dx=dpdx(terrain_material_position)"));
        }
    }
}

#[test]
fn terrain_material_probe_lod_instrumentation_preserves_original_sampling_math() {
    let mut declarations = (0..3)
        .map(|layer| super::super::terrain::arm_function(layer, false))
        .collect::<String>();
    let original = declarations.clone();
    lod::instrument(&mut declarations).unwrap();
    for layer in 0..3 {
        for axis in ["x", "y", "z"] {
            declarations = declarations.replace(&format!("probe_lods[{layer}].{axis}=lod;"), "");
        }
        declarations = declarations.replace(&format!("probe_lods[{layer}].w=footprint;"), "");
    }
    declarations = declarations.replace("\nvar<private> probe_lods:array<vec4<f32>,3>;\n", "");
    assert_eq!(declarations, original);
    assert!(lod::instrument(&mut String::new()).is_err());
    let mut broken = original.replace("let margin=vec2<f32>", "");
    assert!(lod::instrument(&mut broken).is_err());
}
