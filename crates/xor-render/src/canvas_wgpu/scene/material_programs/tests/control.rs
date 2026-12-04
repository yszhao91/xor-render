//! 正式控制变体的Main/AOV可达性与31次查找成本；不是设备绑定数量。
use super::super::generate_controlled_one;
use super::*;

fn directory(graph: MaterialGraph) -> Arc<AuthorProgramDirectory> {
    AuthorProgramDirectory::from_programs([xor_asset::CompiledMaterialProgram::from_graph(
        xor_asset::shared_material_graph_program(Arc::new(graph)).unwrap(),
    )])
    .unwrap()
}
#[test]
fn terrain_control_main_surface_validate_and_lookup_budget_is_explicit() {
    let graph = terrain::recipe().graph().unwrap();
    let d = directory(graph.clone());
    assert_eq!(
        d.programs()[0].as_graph().unwrap().texture_sample_count(),
        27
    );
    for storage in [false, true] {
        for consumer in [ProgramConsumer::Main, ProgramConsumer::SurfaceRoughness] {
            let original = match consumer {
                ProgramConsumer::Main => super::super::super::pipeline::test_author_family_source(
                    storage,
                    true,
                    true,
                    crate::production::SpecularAaMode::GeometricAndTexture,
                    0,
                    false,
                    false,
                    false,
                ),
                ProgramConsumer::SurfaceRoughness => {
                    super::super::super::surface_outputs::test_author_surface_source(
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
                        crate::production::SpecularAaMode::GeometricAndTexture,
                    )
                }
            };
            let source = generate_controlled_one(&d.programs()[0], consumer, 7)
                .unwrap()
                .apply(original, consumer, storage)
                .unwrap();
            shaders::validate(source.host());
            assert!(source.host().contains("@binding(52)"));
            assert_eq!(
                source.host().matches("let terrain_control_value=").count(),
                1
            );
            assert_eq!(
                source
                    .host()
                    .matches("textureLoad(terrain_control,")
                    .count(),
                4
            );
            assert!(source
                .host()
                .contains("ag_control_weights(ag_terrain_weights"));
        }
    }
    let mut costly = graph;
    for (id, slot) in [(100, Slot::Emissive), (102, Slot::BaseColor)] {
        costly.nodes.push(Node {
            id,
            operation: Op::Sample { slot, uv: None },
        });
        costly.nodes.push(Node {
            id: id + 1,
            operation: Op::Swizzle {
                input: id,
                components: vec![0, 1, 2],
            },
        });
    }
    costly.nodes.push(Node {
        id: 104,
        operation: Op::Add { a: 101, b: 103 },
    });
    costly.outputs.emissive = Some(104);
    let costly = directory(costly);
    assert_eq!(
        costly.programs()[0]
            .as_graph()
            .unwrap()
            .texture_sample_count(),
        29
    );
    assert!(generate_controlled_one(&costly.programs()[0], ProgramConsumer::Main, 31).is_err());
}
#[test]
fn control_surface_without_reachable_weights_keeps_original_source_and_main_rejects() {
    let d = directory(MaterialGraph::new(
        vec![
            Node {
                id: 0,
                operation: Op::Constant {
                    value: Value::Vec2([0.1, 0.5]),
                },
            },
            Node {
                id: 1,
                operation: Op::Constant {
                    value: Value::Vec2([10., 50.]),
                },
            },
            Node {
                id: 2,
                operation: Op::Constant {
                    value: Value::Scalar(40.),
                },
            },
            Node {
                id: 3,
                operation: Op::TerrainWeights {
                    slope: 0,
                    height: 1,
                    macro_scale: 2,
                },
            },
            Node {
                id: 4,
                operation: Op::Constant {
                    value: Value::Scalar(0.4),
                },
            },
        ],
        Output {
            base_color: Some(3),
            roughness: Some(4),
            ..Default::default()
        },
    ));
    let original = super::super::super::surface_outputs::test_author_surface_source(
        true,
        true,
        true,
        crate::canvas::CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            object_id: false,
            motion_vectors: false,
        },
        false,
        crate::production::SpecularAaMode::Disabled,
    );
    let ordinary = generate_one(&d.programs()[0], ProgramConsumer::SurfaceRoughness, 31)
        .unwrap()
        .apply(original.clone(), ProgramConsumer::SurfaceRoughness, true)
        .unwrap();
    let controlled =
        generate_controlled_one(&d.programs()[0], ProgramConsumer::SurfaceRoughness, 31)
            .unwrap()
            .apply(original, ProgramConsumer::SurfaceRoughness, true)
            .unwrap();
    assert_eq!(
        ordinary, controlled,
        "没有可达权重不伪造Control读取或修改原AOV"
    );
    shaders::validate(controlled.host());
    let ordinary = directory(MaterialGraph::new(
        vec![Node {
            id: 0,
            operation: Op::Constant {
                value: Value::Vec3([0.5; 3]),
            },
        }],
        Output {
            base_color: Some(0),
            ..Default::default()
        },
    ));
    assert!(generate_controlled_one(&ordinary.programs()[0], ProgramConsumer::Main, 31).is_err());
}
