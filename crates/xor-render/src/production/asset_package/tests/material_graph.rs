//! 新运行包只接受同作者图的严格冷结果，低额度和坏标签不能启动 GPU。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use xor_asset::{
    MaterialGraph, MaterialGraphNode, MaterialGraphOperation as Op, MaterialGraphOverride,
    MaterialGraphSurfaceOutput, MaterialGraphValue,
};

#[test]
fn e91_v24_graph_source_roundtrip_joint_capacity_and_cold_rejection() {
    let source = Arc::new(MaterialGraph::new(
        vec![MaterialGraphNode {
            id: 7,
            operation: Op::Constant {
                value: MaterialGraphValue::Scalar(0.32),
            },
        }],
        MaterialGraphSurfaceOutput {
            roughness: Some(7),
            ..Default::default()
        },
    ));
    let graph = Arc::new(
        xor_asset::compile_shared_material_graph(source.clone(), Default::default()).unwrap(),
    );
    let mut assets = RenderAssetSnapshot {
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            key: "m".into(),
            revision: 1,
            label: "M".into(),
            surface: Default::default(),
            textures: Default::default(),
            program: Some(xor_asset::ReadyMaterialProgram::from_surface(
                xor_asset::CompiledMaterialProgram::from_graph(graph.clone()),
            )),
        }],
        material_instances: vec![RenderMaterialInstanceAsset {
            key: "i".into(),
            revision: 2,
            label: "I".into(),
            parent: "m".into(),
            overrides: RenderMaterialOverrides {
                program: Some(MaterialProgramOverride::Disabled),
                ..Default::default()
            },
        }],
        ..Default::default()
    };
    let options = RuntimeRenderOptions::default();
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let restored = loaded.assets.materials[0]
        .surface_program()
        .unwrap()
        .as_graph()
        .unwrap();
    assert_eq!(restored.digest(), graph.digest());
    assert_eq!(restored.author_graph(), &source);
    assert_eq!(
        loaded.assets.material_instances[0].overrides.program,
        Some(MaterialProgramOverride::Disabled)
    );
    assert_eq!(
        loaded.stats.decoded_unique_payload_bytes,
        encoded.stats().decoded_unique_payload_bytes
    );
    assert!(loaded.stats.decoded_unique_payload_bytes > graph.logical_bytes());

    let source_bytes = super::super::graph_source::encode(&source).unwrap();
    let start = encoded
        .metadata()
        .windows(source_bytes.len())
        .position(|w| w == source_bytes)
        .unwrap();
    let mut unknown_tag = encoded.metadata().to_vec();
    unknown_tag[start - 5] = 255;
    assert!(decode_render_asset_package(&unknown_tag, encoded.payload(), limits).is_err());
    let mut bad_source = encoded.metadata().to_vec();
    let output = b"\"roughness\":7";
    let index = source_bytes
        .windows(output.len())
        .position(|w| w == output)
        .unwrap();
    bad_source[start + index + output.len() - 1] = b'9';
    assert!(decode_render_asset_package(&bad_source, encoded.payload(), limits).is_err());
    for strict in [
        RenderAssetPackageLimits {
            max_decoded_payload_bytes: 0,
            ..limits
        },
        RenderAssetPackageLimits {
            max_total_string_bytes: source_bytes.len() as u64 - 1,
            ..limits
        },
    ] {
        assert!(encode_render_asset_package(&assets, &options, strict).is_err());
        assert!(
            decode_render_asset_package(encoded.metadata(), encoded.payload(), strict).is_err()
        );
    }
    assets.materials[0].program = None;
    assets.material_instances[0].overrides.program = None;
    // 此无图分支验证历史V1；新图产品Default128继续由上面的原options消费。
    let old_options = RuntimeRenderOptions::new(ProductionRendererConfig {
        scene_optional_pipeline_limit: 64,
        ..options.renderer_config()
    })
    .unwrap();
    let old = encode_render_asset_package(&assets, &old_options, limits).unwrap();
    assert_eq!(
        decode_render_asset_package(old.metadata(), old.payload(), limits)
            .unwrap()
            .package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );

    let mut object = CanvasSceneObject::new("inline", CanvasSceneShape::Cube);
    object.material.inline_graph = Some(MaterialGraphOverride::Graph(source));
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    assert!(validate_render_scene_package_version(&scene, 23).is_err());
    let scene_only = encode_render_asset_package_for_scene(
        &RenderAssetSnapshot::default(),
        &options,
        &scene,
        limits,
    )
    .unwrap();
    assert_eq!(
        decode_render_asset_package(scene_only.metadata(), scene_only.payload(), limits)
            .unwrap()
            .package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let invalid = Arc::new(MaterialGraph::new(
        vec![],
        MaterialGraphSurfaceOutput {
            roughness: Some(8),
            ..Default::default()
        },
    ));
    scene.objects[0].material.inline_graph = Some(MaterialGraphOverride::Graph(invalid));
    assert!(
        encode_render_asset_package_for_scene(
            &RenderAssetSnapshot::default(),
            &options,
            &scene,
            limits
        )
        .is_err()
    );
    assert!(validate_render_scene_material_graphs(&scene, limits, 0).is_err());
}
