//! 正式完整Main与AOV shader均验证三层PBR、世界法线和有界显式LOD。
use super::*;
pub(super) fn recipe() -> xor_asset::TerrainMaterialRecipe {
    xor_asset::TerrainMaterialRecipe {
        version: 1,
        terrain_sampling: Default::default(),
        color_variation: None,
        micro_height: None,
        layers: std::array::from_fn(|i| xor_asset::TerrainMaterialLayer {
            name: format!("layer{i}"),
            base_color: "asset:0000000000000001".into(),
            normal: "asset:0000000000000002".into(),
            arm: "asset:0000000000000003".into(),
        }),
        tile_size: 1024,
        gutter: 32,
        meters_per_tile: [2., 3., 4.],
        slope: [0.15, 0.55],
        height: [50., 150.],
        macro_scale: 40.,
    }
}
mod memo;
#[test]
fn terrain_three_layer_main_and_surface_shader_validate() {
    validate_terrain_shader(recipe());
}

#[test]
fn stochastic_terrain_height_blend_main_and_surface_shader_validate() {
    let mut terrain = recipe();
    terrain.version = 2;
    terrain.terrain_sampling = xor_asset::TerrainSampling::Stochastic;
    terrain.color_variation = Some(xor_asset::TerrainColorVariation {
        scales_m: [45.0, 300.0],
        strengths: [0.16, 0.18],
    });
    terrain.micro_height = Some(xor_asset::TerrainMaterialMicroHeight {
        sources: std::array::from_fn(|_| "asset:0000000000000004".into()),
        strength: 0.5,
        transition: 0.2,
    });
    memo::validate_pair(&terrain);
    validate_terrain_shader(terrain);
}

#[test]
fn stochastic_terrain_shares_only_reachable_slots_with_identical_sampling_inputs() {
    let mut recipe = recipe();
    recipe.terrain_sampling = xor_asset::TerrainSampling::Stochastic;
    let program = |graph| {
        xor_asset::CompiledMaterialProgram::from_graph(
            xor_asset::shared_material_graph_program(Arc::new(graph)).unwrap(),
        )
    };
    let mut graph = recipe.graph().unwrap();
    let full = program(graph.clone());
    let groups = |p: &xor_asset::CompiledMaterialProgram, consumer, expected: Option<u8>| {
        let host = match consumer {
            ProgramConsumer::Main => super::super::super::pipeline::test_author_family_source(
                false,
                true,
                true,
                crate::production::SpecularAaMode::Disabled,
                0,
                false,
                false,
                false,
            ),
            ProgramConsumer::SurfaceRoughness => {
                super::super::super::surface_outputs::test_author_surface_source(
                    false,
                    true,
                    true,
                    crate::canvas::CanvasAuxiliaryOutputs {
                        normal_roughness: true,
                        ..Default::default()
                    },
                    false,
                    crate::production::SpecularAaMode::Disabled,
                )
            }
        };
        let source = generate_one(p, consumer, 7)
            .unwrap()
            .apply(host, consumer, false)
            .unwrap();
        super::shaders::validate(source.host());
        let expected = expected.map(|mask| format!("=ag_terrain_group_{mask}("));
        assert_eq!(
            source.host().matches("=ag_terrain_group_").count(),
            usize::from(expected.is_some())
        );
        if let Some(call) = expected {
            assert!(source.host().contains(&call));
        }
    };
    groups(&full, ProgramConsumer::Main, Some(7));
    groups(&full, ProgramConsumer::SurfaceRoughness, Some(6));
    // 改变一个槽的采样边界，再改变第二个槽的周期节点；即使数值相等也不能替换作者依赖。
    if let Op::TerrainSample {
        gutter_fraction, ..
    } = &mut graph.nodes[6].operation
    {
        *gutter_fraction = f32::from_bits(gutter_fraction.to_bits() + 1);
    }
    groups(&program(graph.clone()), ProgramConsumer::Main, Some(5));
    let id = graph.nodes.len() as u32;
    graph.nodes.push(Node {
        id,
        operation: Op::Constant {
            value: Value::Vec3([3.0, 2.0, 5.0]),
        },
    });
    if let Op::TerrainSample {
        meters_per_tile, ..
    } = &mut graph.nodes[7].operation
    {
        *meters_per_tile = id;
    }
    groups(&program(graph), ProgramConsumer::Main, None);
}

fn validate_terrain_shader(recipe: xor_asset::TerrainMaterialRecipe) {
    let stochastic = recipe.terrain_sampling.is_stochastic();
    let compiled =
        xor_asset::shared_material_graph_program(Arc::new(recipe.graph().unwrap())).unwrap();
    let directory =
        AuthorProgramDirectory::from_programs([xor_asset::CompiledMaterialProgram::from_graph(
            compiled,
        )])
        .unwrap();
    for storage in [false, true] {
        for quality in [
            crate::production::SpecularAaMode::Disabled,
            crate::production::SpecularAaMode::GeometricAndTexture,
            crate::production::SpecularAaMode::TextureFootprint,
        ] {
            let original = super::super::super::pipeline::test_author_family_source(
                storage, true, true, quality, 0, false, false, false,
            );
            let main = generate_one(&directory.programs()[0], ProgramConsumer::Main, 7)
                .unwrap()
                .apply(original, ProgramConsumer::Main, storage)
                .unwrap();
            super::shaders::validate(main.host());
            assert_eq!(
                main.host().contains("ag_terrain_color_variation("),
                recipe.color_variation.is_some()
            );
            if stochastic {
                if recipe.micro_height.is_some() {
                    verify_height_layers(main.host(), 15);
                } else {
                    assert!(main.host().contains("=ag_terrain_group_7("));
                }
            } else {
                assert!(main.host().contains("ag_terrain_0"));
                assert!(main.host().contains("ag_terrain_1"));
            }
            if recipe.micro_height.is_some() {
                assert!(main.host().contains("ag_terrain_arm_2"));
            } else if !stochastic {
                assert!(main.host().contains("ag_terrain_2"));
            }
            assert!(main.host().contains("textureSampleLevel"));
            assert_eq!(main.host().contains("ag_terrain_stochastic("), stochastic);
            let original = super::super::super::surface_outputs::test_author_surface_source(
                storage,
                true,
                true,
                crate::canvas::CanvasAuxiliaryOutputs {
                    depth: true,
                    normal_roughness: true,
                    object_id: true,
                    motion_vectors: false,
                },
                false,
                quality,
            );
            let surface = generate_one(
                &directory.programs()[0],
                ProgramConsumer::SurfaceRoughness,
                7,
            )
            .unwrap()
            .apply(original, ProgramConsumer::SurfaceRoughness, storage)
            .unwrap();
            super::shaders::validate(surface.host());
            assert!(surface.host().contains("author_result.normal"));
            if stochastic && recipe.micro_height.is_some() {
                verify_height_layers(surface.host(), 14);
            }
            assert_eq!(
                surface.host().contains("ag_terrain_stochastic("),
                stochastic
            );
        }
    }
}

#[test]
fn terrain_arm_skip_requires_all_consumers_to_use_the_same_weight() {
    let mut recipe = recipe();
    recipe.version = 2;
    recipe.terrain_sampling = xor_asset::TerrainSampling::Stochastic;
    recipe.micro_height = Some(xor_asset::TerrainMaterialMicroHeight {
        sources: std::array::from_fn(|_| "asset:0000000000000004".into()),
        strength: 0.5,
        transition: 0.2,
    });
    let mut graph = recipe.graph().unwrap();
    let verify = |graph, expected| {
        let program = xor_asset::CompiledMaterialProgram::from_graph(
            xor_asset::shared_material_graph_program(Arc::new(graph)).unwrap(),
        );
        let host = super::super::super::pipeline::test_author_family_source(
            false,
            true,
            true,
            crate::production::SpecularAaMode::Disabled,
            0,
            false,
            false,
            false,
        );
        let fragment = generate_one(&program, ProgramConsumer::Main, 7)
            .unwrap()
            .apply(host, ProgramConsumer::Main, false)
            .unwrap();
        let source = fragment.host();
        assert_eq!(source.matches("if ag_observe_layers ||").count(), expected);
        assert_eq!(
            source.matches("textureLoad(terrain_fine_normals,").count(),
            4
        );
        super::shaders::validate(source);
    };
    verify(graph.clone(), 3);
    // 遮蔽改为直接读第一层。即使混合权重为零，第一层也不能再裁剪。
    if let Op::Swizzle { input, .. } = &mut graph.nodes[14].operation {
        *input = 7;
    }
    verify(graph, 2);
}

/// 三层各调用一次含完整 ARM 的取样组。主面再取色，表面输出只取法线和 ARM。
fn verify_height_layers(host: &str, mask: u8) {
    assert_eq!(host.matches(&format!("=ag_height_{mask}(")).count(), 3);
    assert!(!host.contains("=ag_terrain_group_3("));
    for i in 0..3 {
        assert!(host.contains(&format!("ag_layer{i}=ag_height_{mask}(")));
        assert!(host.contains(&format!("=ag_layer{i}.s2;")));
        assert!(host.contains(&format!("ag_layer{i}.s1*")));
        assert_eq!(host.contains(&format!("ag_layer{i}.s0*")), mask == 15);
    }
}
