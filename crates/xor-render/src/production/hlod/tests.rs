//! 独立冷合同覆盖真实内容、旧内置几何和绝对f64位置，不模拟GPU选择。
use super::capture_hlod_source_proof as capture;
use crate::canvas_scene::*;
use crate::production::*;
use std::sync::Arc;

#[test]
fn hlod_proof_captures_actual_shared_assets_and_absolute_source_before_localization() {
    crate::canvas_scene::hlod_author_forest_requires_atomic_membership_and_preserves_legacy_scene();
    let mut scene = CanvasSceneSnapshot {
        objects: vec![
            CanvasSceneObject::new("proxy", CanvasSceneShape::Cube),
            CanvasSceneObject::new("fine", CanvasSceneShape::Cube),
        ],
        ..Default::default()
    };
    scene.hlod_groups.push(CanvasHlodGroup {
        id: "proxy".into(),
        proxy_object: "proxy".into(),
        fine_objects: vec!["fine".into()],
        children: Vec::new(),
        switch_distance: 10.0,
        source_proof: None,
    });
    let empty = RenderAssetSnapshot::default();
    assert!(
        super::verify_hlod_source_proofs(&CanvasSceneSnapshot::<f32>::default(), &empty, 0)
            .unwrap()
            .is_empty()
    );
    let builtin = capture(&scene, &empty, "proxy").unwrap();
    let graph = |value| {
        Arc::new(xor_asset::MaterialGraph::new(
            vec![xor_asset::MaterialGraphNode {
                id: 1,
                operation: xor_asset::MaterialGraphOperation::Constant {
                    value: xor_asset::MaterialGraphValue::Vec3([value; 3]),
                },
            }],
            xor_asset::MaterialGraphSurfaceOutput {
                base_color: Some(1),
                ..Default::default()
            },
        ))
    };
    scene.objects[1].material.inline_graph =
        Some(xor_asset::MaterialGraphOverride::Graph(graph(0.2)));
    let program = capture(&scene, &empty, "proxy").unwrap();
    scene.objects[1].material.inline_graph =
        Some(xor_asset::MaterialGraphOverride::Graph(graph(0.3)));
    assert_ne!(
        capture(&scene, &empty, "proxy").unwrap(),
        program,
        "同表面不同真实DAG不得继承旧proof"
    );
    scene.objects[1].material.inline_graph = None;
    scene.objects[1].selected = true;
    scene.objects[1].hovered = true;
    assert_eq!(capture(&scene, &empty, "proxy").unwrap(), builtin);
    scene.objects[1].position[0] = 0.25;
    assert_ne!(capture(&scene, &empty, "proxy").unwrap(), builtin);
    scene.objects[1].material.inline_surface.alpha_mode = RenderAlphaMode::Blend;
    assert!(capture(&scene, &empty, "proxy").is_err());
    scene.objects[1].material.inline_surface.alpha_mode = RenderAlphaMode::Opaque;
    scene.objects[1].material.inline_surface.transmission =
        Some(xor_asset::TransmissionParameters { factor: 0.5 });
    assert!(capture(&scene, &empty, "proxy").is_err());
    scene.objects[1].material.inline_surface.transmission = None;
    scene.objects[1].mesh_asset = Some("mesh".into());
    scene.objects[1].material.inline_textures.base_color = Some("color".into());
    let vertex = RenderMeshVertex {
        position: [0.0; 3],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0; 2],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    let mesh = RenderMeshAsset {
        key: "mesh".into(),
        revision: 1,
        vertices: Arc::from([vertex; 3]),
        indices: Arc::from([0, 1, 2]),
        uv1: None,
        animation: None,
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            edge_indices: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            volume_transform: None,
            default_material: None,
        }],
    };
    let mut assets = RenderAssetSnapshot {
        meshes: vec![mesh],
        textures: vec![RenderTextureAsset {
            key: "color".into(),
            revision: 1,
            srgb: true,
            mip_provenance: None,
            cooked_bc7: None,
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([255, 255, 255, 255]),
            }],
        }],
        ..Default::default()
    };
    let old = capture(&scene, &assets, "proxy").unwrap();
    assert_eq!(capture(&scene, &assets.clone(), "proxy").unwrap(), old);
    Arc::make_mut(&mut assets.meshes[0].vertices)[0].normal = [0.0, 1.0, 0.0];
    let normal = capture(&scene, &assets, "proxy").unwrap();
    assert_ne!(normal, old, "修订号不变也必须识别真实顶点属性变化");
    assets.textures[0].mips[0].rgba8 = Arc::from([128, 255, 255, 255]);
    assert_ne!(capture(&scene, &assets, "proxy").unwrap(), normal);
    let library = CompiledMaterialLibrary::compile(&assets);
    verify_sparse_same_source_recovery(&scene, &assets, &library);
    assert!(
        super::source_proof::capture_with_library(&scene, &assets, &library, "proxy", 1).is_err()
    );
    let mut world = crate::canvas_world::CanvasWorldSceneSnapshot {
        objects: scene
            .objects
            .iter()
            .map(|o| {
                let mut value: CanvasSceneObject<f64> =
                    serde_json::from_value(serde_json::to_value(o).unwrap()).unwrap();
                value.position[0] += 1.0e12;
                value
            })
            .collect(),
        ..Default::default()
    };
    world.hlod_groups.clone_from(&scene.hlod_groups);
    let absolute = capture(&world, &assets, "proxy").unwrap();
    world.hlod_groups[0].source_proof = Some(absolute);
    let limit = ProductionRendererConfig::default().geometry_budget_bytes;
    assert_eq!(
        super::verify_hlod_source_proofs(&world, &assets, limit).unwrap(),
        [true]
    );
    assert!(super::verify_hlod_source_proofs(&world, &assets, 1).is_err());
    let mut unknown = world.clone();
    unknown.hlod_groups[0]
        .source_proof
        .as_mut()
        .unwrap()
        .version = 2;
    assert!(super::verify_hlod_source_proofs(&unknown, &assets, limit).is_err());
    world.objects[1].position[0] += 0.125;
    assert_ne!(
        capture(&world, &assets, "proxy").unwrap(),
        absolute,
        "绝对世界位置微小变化不能由local f32舍入吞掉"
    );
    assert_eq!(
        super::verify_hlod_source_proofs(&world, &assets, limit).unwrap(),
        [false]
    );
    world.objects[1].scale = [-1.0, 0.0, 1.0];
    assert!(
        capture(&world, &assets, "proxy").is_ok(),
        "合法退化/镜像不能当作者数据损坏"
    );
}

// 同一合同补验实际冷摘要→小Delta→恢复，不能用永久nonce使资格永不恢复。
fn verify_sparse_same_source_recovery(
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    materials: &CompiledMaterialLibrary,
) {
    let limit = ProductionRendererConfig::default().geometry_budget_bytes;
    let cache = super::HlodAssetDigests::new(assets, materials, limit).unwrap();
    let mut scene = source.clone();
    let mut tree = super::HlodProofTree::build(
        &scene.hlod_groups,
        |id| {
            let object = scene.objects.iter().find(|o| o.id == id).unwrap();
            super::cached_object_digest(object, assets, materials, &cache, limit)
        },
        limit,
    )
    .unwrap();
    let original = capture(&scene, assets, "proxy").unwrap().digest;
    assert_eq!(tree.digest(0), Some(original));
    let position = scene.objects[1].position;
    scene.objects[1].position[0] += 2.0;
    let value =
        super::cached_object_digest(&scene.objects[1], assets, materials, &cache, limit).unwrap();
    let update = tree
        .plan_delta(std::iter::once(("fine".into(), Some(value))), limit)
        .unwrap();
    assert_ne!(tree.planned_digest(&update, 0), Some(original));
    assert_eq!(
        tree.planned_digest(&update, 0),
        Some(capture(&scene, assets, "proxy").unwrap().digest)
    );
    tree.commit(update);
    scene.objects[1].position = position;
    let value =
        super::cached_object_digest(&scene.objects[1], assets, materials, &cache, limit).unwrap();
    let update = tree
        .plan_delta(std::iter::once(("fine".into(), Some(value))), limit)
        .unwrap();
    assert_eq!(tree.planned_digest(&update, 0), Some(original));
    tree.commit(update);
    assert_eq!(tree.digest(0), Some(original));
    let invalid = tree
        .plan_delta(std::iter::once(("fine".into(), None)), limit)
        .unwrap();
    assert_eq!(tree.planned_digest(&invalid, 0), None);
    assert!(
        tree.plan_delta(std::iter::once(("fine".into(), Some(value))), 1)
            .is_err()
    );
}
