//! 同编译图参数和自动/作者覆盖边界；不以层名或sidecar推断材质规则。
use super::*;
use crate::{MaterialGraph, MaterialGraphLimits, MaterialGraphNode, MaterialGraphSurfaceOutput};

fn graph(slope: [f32; 2], height: [f32; 2]) -> CompiledMaterialGraph {
    let operations = [
        O::Constant {
            value: V::Vec2(slope),
        },
        O::Constant {
            value: V::Vec2(height),
        },
        O::Constant {
            value: V::Scalar(140.),
        },
        O::TerrainWeights {
            slope: 0,
            height: 1,
            macro_scale: 2,
        },
    ];
    crate::compile_material_graph(
        &MaterialGraph::new(
            operations
                .into_iter()
                .enumerate()
                .map(|(id, operation)| MaterialGraphNode {
                    id: id as u32,
                    operation,
                })
                .collect(),
            MaterialGraphSurfaceOutput {
                base_color: Some(3),
                ..Default::default()
            },
        ),
        MaterialGraphLimits::default(),
    )
    .unwrap()
}
#[test]
fn original_compiled_constants_drive_macro_weights_and_rock_rejects_grass() {
    let compiled = graph([0.035, 0.16], [125., 235.]);
    let rule = TerrainSubstrateRuleV1::from_compiled(&compiled).unwrap();
    assert_eq!(rule.macro_scale, 140.);
    let angle = 28_f32.to_radians();
    let weights = rule
        .automatic_weights([28., 20., 30.], [angle.sin(), angle.cos(), 0.])
        .unwrap();
    assert!((weights[2] - 0.73).abs() < 0.01, "28度原材质已以岩层为主");
    assert!(weights[0] <= 0.28);
    assert_eq!(
        rule.automatic_weights([0., 236., 0.], [0., 1., 0.])
            .unwrap(),
        [0., 0., 1.]
    );
    let edited = TerrainSubstrateRuleV1::from_compiled(&graph([0.25, 0.5], [300., 400.])).unwrap();
    assert!(
        edited
            .automatic_weights([28., 20., 30.], [angle.sin(), angle.cos(), 0.])
            .unwrap()[2]
            < weights[2]
    );
}
#[test]
fn original_control_coverage_is_preserved_and_partial_coverage_is_premultiplied() {
    let automatic = [0.2, 0.3, 0.5];
    assert_eq!(
        terrain_substrate_controlled(automatic, [0.; 4]).unwrap(),
        automatic
    );
    assert_eq!(
        terrain_substrate_controlled(automatic, [0., 1., 0., 1.]).unwrap(),
        [0., 1., 0.]
    );
    let weights = terrain_substrate_controlled(automatic, [0.25, 0., 0., 0.25]).unwrap();
    assert!((weights[0] - 0.4).abs() < 1e-6);
    assert!((weights[1] - 0.225).abs() < 1e-6);
    assert!((weights[2] - 0.375).abs() < 1e-6);
    assert!(terrain_substrate_controlled(automatic, [1., 0., 0., 0.5]).is_err());
    let mut invalid =
        TerrainSubstrateRuleV1::from_compiled(&graph([0.035, 0.16], [125., 235.])).unwrap();
    invalid.macro_scale = 1e-30;
    assert!(invalid
        .automatic_weights([1e6, 0., 1e6], [0., 1., 0.])
        .is_err());
    assert!(invalid.automatic_weights([0.; 3], [0.; 3]).is_err());
}
