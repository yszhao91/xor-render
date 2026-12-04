//! 原静态作者域receipt/真实准备源综合；没有将CPU合同称GPU GI图像验证。
use super::*;
use crate::{
    canvas_scene::{
        CanvasProjection, CanvasSceneCamera, CanvasSceneObject, CanvasSceneShape,
        CanvasSceneSnapshot,
    },
    production::{
        RenderAssetSnapshot, RenderLightmapAsset, RenderMeshAnimation, RenderMeshAsset,
        RenderMeshVertex, RenderPrimitiveAnimation, RenderSubmesh,
    },
};
use std::sync::Arc;

#[test]
fn static_lightmap_source_receipt_keeps_camera_selection_and_excludes_actual_dynamic_sources() {
    let object: CanvasSceneObject<f64> = serde_json::from_value(
        serde_json::to_value(CanvasSceneObject::new("wall", CanvasSceneShape::Cube)).unwrap(),
    )
    .unwrap();
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mut assets = RenderAssetSnapshot::default();
    let before = capture_lightmap_bake_source(&scene, &assets).unwrap();
    scene.objects[0].selected = true;
    scene.objects[0].hovered = true;
    scene.objects[0].pick_path.push([1.0; 3]);
    scene.camera = Some(CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        position: [100_000.0, 5.0, 8.0],
        rotation_degrees: [0.0; 3],
        target: Some([100_000.0, 0.0, 0.0]),
        up: None,
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 40.0,
            near: 0.1,
            far: 1_000.0,
        },
    });
    assert_eq!(
        capture_lightmap_bake_source(&scene, &assets).unwrap().proof,
        before.proof
    );
    // 原f64作者位模式，不从局部f32反推；微小位移仍使烘焙陈旧。
    scene.objects[0].position[0] = 100_000.0;
    let far = capture_lightmap_bake_source(&scene, &assets).unwrap().proof;
    scene.objects[0].position[0] = f64::from_bits(100_000.0_f64.to_bits() + 1);
    assert_ne!(
        capture_lightmap_bake_source(&scene, &assets).unwrap().proof,
        far
    );
    scene.objects[0].position = [0.0; 3];
    let mut person = scene.objects[0].clone();
    person.id = "person".into();
    person.mesh_asset = Some("dynamic".into());
    let static_mesh = mesh("static");
    let mut dynamic = mesh("dynamic");
    dynamic.animation = Some(Arc::new(RenderMeshAnimation {
        source: Arc::new(xor_asset::ModelDynamicScene {
            import_scale: 1.0,
            nodes: vec![xor_asset::ModelDynamicNode {
                morph_weights: Vec::new(),
                source_index: 42,
                parent: None,
                local: xor_asset::ModelNodeTransform::Trs {
                    translation: [0.0; 3],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                },
            }],
            skins: Vec::new(),
            clips: Vec::new(),
        }),
        primitives: vec![RenderPrimitiveAnimation {
            vertex_start: 0,
            vertex_count: 3,
            node: 0,
            skin: None,
            morph_targets: Vec::new(),
        }],
    }));
    dynamic.validate().unwrap();
    scene.objects.push(person);
    assets.meshes.push(dynamic.clone());
    let captured = capture_lightmap_bake_source(&scene, &assets).unwrap();
    assert_eq!(captured.proof, before.proof);
    assert_eq!(captured.unsupported_dynamic_ids, ["person"]);
    assert_eq!(captured.static_object_ids, ["wall"]);
    scene.objects[1].position = [7.0; 3];
    assert_eq!(
        capture_lightmap_bake_source(&scene, &assets).unwrap().proof,
        before.proof
    );
    let manifest = xor_asset::LightmapManifest {
        version: 1,
        hdr_path: "bake.hdr".into(),
        source_proof: before.proof,
        receivers: vec![xor_asset::LightmapReceiver {
            object_id: "wall".into(),
            uv_scale: [1.0; 2],
            uv_offset: [0.0; 2],
        }],
    };
    let payload = xor_asset::LightmapPayload::from_rgba32f(
        1,
        1,
        Arc::from([[8.0, 4.0, 2.0, 1.0]]),
        manifest,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let prepared =
        RenderLightmapAsset::from_payload("bake", 1, payload, Default::default()).unwrap();
    assert_eq!(prepared.rgba32f()[0], [8.0, 4.0, 2.0, 1.0]);
    assert_eq!(
        half::f16::from_bits(u16::from_le_bytes(
            prepared.rgba16f_le()[..2].try_into().unwrap()
        ))
        .to_f32(),
        8.0
    );
    let binding =
        CanvasLightmapBinding::from_manifest("bake", prepared.manifest(), "wall").unwrap();
    assert_eq!(
        qualify_lightmap_receiver(&binding, "wall", &prepared, &static_mesh, before.proof).unwrap(),
        CanvasLightmapState::Ready
    );
    assert_eq!(
        qualify_lightmap_receiver(&binding, "wall", &prepared, &dynamic, before.proof).unwrap(),
        CanvasLightmapState::Unsupported
    );
    assert_eq!(
        qualify_lightmap_receiver(&binding, "wall", &prepared, &static_mesh, far).unwrap(),
        CanvasLightmapState::Stale
    );
}
fn mesh(key: &str) -> RenderMeshAsset {
    RenderMeshAsset {
        key: key.into(),
        revision: 1,
        vertices: Arc::from([
            RenderMeshVertex {
                position: [0.0, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            },
            RenderMeshVertex {
                position: [1.0, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            },
            RenderMeshVertex {
                position: [0.0, 0.0, 1.0],
                normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            },
        ]),
        indices: Arc::from([0, 1, 2]),
        uv1: Some(Arc::from([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]])),
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            index_start: 0,
            index_count: 3,
            material_slot: 0,
            default_material: None,
            uv1_available: true,
            tangent_tex_coord: 0,
            volume_transform: None,
            edge_indices: None,
        }],
        animation: None,
    }
}
