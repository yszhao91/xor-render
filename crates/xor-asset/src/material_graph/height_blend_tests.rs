//! 强合同：共享ARM采样真实计费、精确参数引用与编辑失败原作者保全。
use super::*;
use MaterialGraphOperation as O;
fn graph() -> MaterialGraph {
    let operations = vec![
        O::Constant {
            value: MaterialGraphValue::Vec3([0.4, 0.6, 0.]),
        },
        O::Constant {
            value: MaterialGraphValue::Vec3([2., 3., 4.]),
        },
        O::Constant {
            value: MaterialGraphValue::Scalar(1.),
        },
        O::Constant {
            value: MaterialGraphValue::Scalar(0.2),
        },
        O::TerrainArmSample {
            layer: 0,
            meters_per_tile: 1,
            gutter_fraction: 0.03125,
        },
        O::TerrainArmSample {
            layer: 1,
            meters_per_tile: 1,
            gutter_fraction: 0.03125,
        },
        O::TerrainArmSample {
            layer: 2,
            meters_per_tile: 1,
            gutter_fraction: 0.03125,
        },
        O::TerrainHeightWeights {
            weights: 0,
            arm_samples: [4, 5, 6],
            strength: 2,
            transition: 3,
        },
        O::TerrainSample {
            slot: MaterialGraphTextureSlot::BaseColor,
            weights: 7,
            meters_per_tile: 1,
            gutter_fraction: 0.03125,
        },
        O::TerrainSample {
            slot: MaterialGraphTextureSlot::Normal,
            weights: 7,
            meters_per_tile: 1,
            gutter_fraction: 0.03125,
        },
        O::TerrainArmBlend {
            weights: 7,
            arm_samples: [4, 5, 6],
        },
        O::Swizzle {
            input: 10,
            components: vec![1],
        },
    ];
    MaterialGraph::new(
        operations
            .into_iter()
            .enumerate()
            .map(|(i, operation)| MaterialGraphNode {
                id: i as u32,
                operation,
            })
            .collect(),
        MaterialGraphSurfaceOutput {
            base_color: Some(8),
            normal_world: Some(9),
            roughness: Some(11),
            ..Default::default()
        },
    )
}
#[test]
fn shared_arm_micro_height_graph_keeps_27_samples_and_typed_wire() {
    let g = graph();
    let ir = compile_material_graph(&g, MaterialGraphLimits::default()).unwrap();
    assert_eq!(ir.texture_mask(), 7);
    assert_eq!(ir.texture_sample_count(), 27);
    assert!(compile_material_graph(
        &g,
        MaterialGraphLimits {
            max_samples: 26,
            ..Default::default()
        }
    )
    .is_err());
    assert!(compile_material_graph(
        &g,
        MaterialGraphLimits {
            max_samples: 27,
            ..Default::default()
        }
    )
    .is_ok());
    let bytes = serde_json::to_vec(&g).unwrap();
    assert_eq!(serde_json::from_slice::<MaterialGraph>(&bytes).unwrap(), g);
    // 独立采样节点不能以相同参数声明抵扣真实采样费用。
    let mut duplicate = g.clone();
    duplicate.nodes.push(MaterialGraphNode {
        id: 12,
        operation: duplicate.nodes[4].operation.clone(),
    });
    duplicate.nodes.push(MaterialGraphNode {
        id: 13,
        operation: duplicate.nodes[5].operation.clone(),
    });
    assert!(compile_material_graph(&duplicate, MaterialGraphLimits::default()).is_err());
}
#[test]
fn height_reuse_rejects_different_node_border_layer_and_blend_sample_identity() {
    let original = graph();
    let mut invalid = original.clone();
    invalid.nodes.push(MaterialGraphNode {
        id: 12,
        operation: O::Constant {
            value: MaterialGraphValue::Vec3([2., 3., 4.]),
        },
    });
    if let O::TerrainSample {
        meters_per_tile, ..
    } = &mut invalid.nodes[8].operation
    {
        *meters_per_tile = 12;
    }
    assert!(compile_material_graph(&invalid, MaterialGraphLimits::default()).is_err());
    let mut invalid = original.clone();
    if let O::TerrainArmSample {
        gutter_fraction, ..
    } = &mut invalid.nodes[5].operation
    {
        *gutter_fraction = 0.0625;
    }
    assert!(compile_material_graph(&invalid, MaterialGraphLimits::default()).is_err());
    let mut invalid = original.clone();
    if let O::TerrainHeightWeights { arm_samples, .. } = &mut invalid.nodes[7].operation {
        *arm_samples = [5, 4, 6];
    }
    assert!(compile_material_graph(&invalid, MaterialGraphLimits::default()).is_err());
    let mut invalid = original.clone();
    if let O::TerrainArmBlend { arm_samples, .. } = &mut invalid.nodes[10].operation {
        *arm_samples = [4, 5, 4];
    }
    assert!(compile_material_graph(&invalid, MaterialGraphLimits::default()).is_err());
    let mut target = Some(MaterialGraphOverride::Graph(std::sync::Arc::new(original)));
    let before = target.clone();
    for (id, value) in [(2, -0.01), (2, 1.01), (3, 0.), (3, 1.01)] {
        assert!(MaterialGraphEdit::SetConstant {
            id,
            value: MaterialGraphValue::Scalar(value)
        }
        .apply_to(&mut target)
        .is_err());
        assert_eq!(target, before);
    }
    MaterialGraphEdit::SetConstant {
        id: 2,
        value: MaterialGraphValue::Scalar(0.),
    }
    .apply_to(&mut target)
    .unwrap();
}
