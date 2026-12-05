use super::recipe;
use crate::material_graph::*;

#[test]
fn v1_default_wire_is_unchanged_and_v2_has_explicit_shared_27_sample_graph() {
    let v1 = recipe(1);
    let bytes = serde_json::to_vec(&v1).unwrap();
    assert!(!serde_json::from_slice::<serde_json::Value>(&bytes)
        .unwrap()
        .as_object()
        .unwrap()
        .contains_key("micro_height"));
    assert_eq!(
        serde_json::from_slice::<TerrainMaterialRecipe>(&bytes).unwrap(),
        v1
    );
    let old = v1.graph().unwrap();
    assert_eq!(old.nodes.len(), 11);
    assert_eq!(old.outputs.base_color, Some(5));
    assert_eq!(old.outputs.normal_world, Some(6));
    let v2 = recipe(2);
    let graph = v2.graph().unwrap();
    assert_eq!(graph.nodes.len(), 17);
    assert_eq!(graph.outputs.base_color, Some(11));
    assert_eq!(graph.outputs.normal_world, Some(12));
    assert!(matches!(
        graph.nodes[5].operation,
        MaterialGraphOperation::Constant {
            value: MaterialGraphValue::Scalar(0.5)
        }
    ));
    assert!(matches!(
        graph.nodes[6].operation,
        MaterialGraphOperation::Constant {
            value: MaterialGraphValue::Scalar(0.1)
        }
    ));
    assert!(matches!(
        graph.nodes[10].operation,
        MaterialGraphOperation::TerrainHeightWeights {
            weights: 4,
            arm_samples: [7, 8, 9],
            strength: 5,
            transition: 6,
        }
    ));
    assert!(matches!(
        graph.nodes[13].operation,
        MaterialGraphOperation::TerrainArmBlend {
            weights: 10,
            arm_samples: [7, 8, 9]
        }
    ));
    assert_eq!(
        compile_material_graph(&graph, Default::default())
            .unwrap()
            .texture_sample_count(),
        27
    );
    assert!(compile_material_graph(
        &graph,
        MaterialGraphLimits {
            max_samples: 26,
            ..Default::default()
        }
    )
    .is_err());
    let wire = serde_json::to_vec(&v2).unwrap();
    assert_eq!(
        serde_json::from_slice::<TerrainMaterialRecipe>(&wire).unwrap(),
        v2
    );
}

#[test]
fn v2_requires_real_keys_all_three_sources_and_finite_unitless_parameters() {
    let mut bad = recipe(1);
    bad.micro_height = recipe(2).micro_height;
    assert!(bad.validate().is_err());
    bad.version = 2;
    bad.micro_height = None;
    assert!(bad.validate().is_err());
    for (strength, transition) in [
        (f32::NAN, 0.1),
        (-0.1, 0.1),
        (1.1, 0.1),
        (0.5, 0.),
        (0.5, 1.1),
        (0.5, f32::INFINITY),
    ] {
        let mut bad = recipe(2);
        let m = bad.micro_height.as_mut().unwrap();
        m.strength = strength;
        m.transition = transition;
        assert!(bad.validate().is_err());
    }
    let mut valid = recipe(2);
    valid.micro_height.as_mut().unwrap().strength = 0.;
    valid.graph().unwrap();
    valid.micro_height.as_mut().unwrap().sources[0] = "height-from-color".into();
    assert!(valid.validate().is_err());
}

#[test]
fn stochastic_roundtrip_changes_program_identity_and_charges_physical_samples() {
    for version in [1, 2] {
        let mut recipe = recipe(version);
        let periodic = recipe.graph().unwrap();
        let old = compile_material_graph(&periodic, Default::default()).unwrap();
        let old_wire = serde_json::to_value(&periodic).unwrap();
        assert!(old_wire.get("terrain_sampling").is_none());
        recipe.terrain_sampling = TerrainSampling::Stochastic;
        let source = recipe.graph().unwrap();
        let encoded = serde_json::to_value(&source).unwrap();
        assert_eq!(encoded["terrain_sampling"], "stochastic");
        let reopened: MaterialGraph = serde_json::from_value(encoded).unwrap();
        assert_eq!(source, reopened.clone());
        assert_ne!(periodic, reopened);
        let compiled = compile_material_graph(&reopened, Default::default()).unwrap();
        assert_ne!(old.digest(), compiled.digest());
        assert_eq!(old.texture_sample_count(), 27);
        assert_eq!(compiled.texture_sample_count(), 81);
        assert!(compiled.accepts_extra_texture_samples(4));
        assert!(!compiled.accepts_extra_texture_samples(6));
        let tight = MaterialGraphLimits {
            max_samples: 80,
            ..Default::default()
        };
        assert!(compile_material_graph(&reopened, tight).is_err());
    }
}

#[test]
fn terrain_color_variation_roundtrip_preserves_resources_and_rejects_invalid_scales() {
    for version in [1, 2] {
        let mut recipe = recipe(version);
        let old_graph = recipe.graph().unwrap();
        let old = compile_material_graph(&old_graph, Default::default()).unwrap();
        assert!(serde_json::to_value(&recipe)
            .unwrap()
            .get("color_variation")
            .is_none());
        let optics = TerrainColorVariation {
            scales_m: [45.0, 300.0],
            strengths: [0.16, 0.18],
        };
        recipe.color_variation = Some(optics);
        let source = recipe.graph().unwrap();
        let restored: MaterialGraph =
            serde_json::from_value(serde_json::to_value(&source).unwrap()).unwrap();
        let compiled = compile_material_graph(&restored, Default::default()).unwrap();
        assert_ne!(old.digest(), compiled.digest());
        assert_eq!(old.texture_sample_count(), compiled.texture_sample_count());
        assert_eq!(old.texture_mask(), compiled.texture_mask());
        assert_eq!(source.nodes[..old_graph.nodes.len()], old_graph.nodes);
        assert_eq!(source.outputs.normal_world, old_graph.outputs.normal_world);
        assert_eq!(source.outputs.roughness, old_graph.outputs.roughness);
        assert_eq!(source.outputs.occlusion, old_graph.outputs.occlusion);
        assert_eq!(
            source.nodes.last().unwrap().id,
            source.outputs.base_color.unwrap()
        );
        assert_eq!(
            serde_json::from_value::<super::TerrainMaterialRecipe>(
                serde_json::to_value(&recipe).unwrap()
            )
            .unwrap(),
            recipe
        );
        let mut edit = Some(MaterialGraphOverride::Graph(std::sync::Arc::new(source)));
        let scales = old_graph.nodes.len() as u32;
        assert!(MaterialGraphEdit::SetConstant {
            id: scales,
            value: MaterialGraphValue::Vec2([300.0, 45.0])
        }
        .apply_to(&mut edit)
        .is_err());
        MaterialGraphEdit::SetConstant {
            id: scales,
            value: MaterialGraphValue::Vec2([60.0, 300.0]),
        }
        .apply_to(&mut edit)
        .unwrap();
        for invalid in [
            TerrainColorVariation {
                scales_m: [0.0, 200.0],
                ..optics
            },
            TerrainColorVariation {
                scales_m: [100.0, 100.0],
                ..optics
            },
            TerrainColorVariation {
                strengths: [0.4, f32::NAN],
                ..optics
            },
        ] {
            recipe.color_variation = Some(invalid);
            assert!(recipe.graph().is_err());
        }
    }
}
