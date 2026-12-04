//! CPU和真实GPU共用同一作者mesh/receipt，不在测试里造第二证明算法。
use crate::{canvas_scene::*, production::*};
use std::sync::Arc;
use xor_asset::{
    EnvironmentMetadata, LightmapManifest, LightmapPayload, LightmapPayloadLimits, LightmapReceiver,
};

pub(in crate::canvas_wgpu::scene) fn fixture() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let vertices = [
        [-0.5, -0.5, 0.0],
        [0.5, -0.5, 0.0],
        [0.5, 0.5, 0.0],
        [-0.5, 0.5, 0.0],
    ];
    let uv = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    let mesh = RenderMeshAsset {
        key: "lightmapped-quad".into(),
        revision: 1,
        vertices: vertices
            .into_iter()
            .zip(uv)
            .map(|(position, uv)| RenderMeshVertex {
                position,
                uv,
                normal: [0., 0., 1.],
                tangent: [1., 0., 0., 1.],
            })
            .collect::<Vec<_>>()
            .into(),
        indices: vec![0, 1, 2, 0, 2, 3].into(),
        uv1: Some(Arc::from(uv)),
        animation: None,
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            index_start: 0,
            index_count: 6,
            material_slot: 0,
            default_material: None,
            edge_indices: None,
            uv1_available: true,
            tangent_tex_coord: 0,
            volume_transform: None,
        }],
    };
    let objects = ["left", "right"]
        .into_iter()
        .enumerate()
        .map(|(i, id)| {
            let mut object = CanvasSceneObject::new(id, CanvasSceneShape::Cube);
            object.mesh_asset = Some(mesh.key.clone());
            object.position = [if i == 0 { -0.5 } else { 0.5 }, 0., 0.];
            object.scale = [1.; 3];
            object.cast_shadows = false;
            object.material.inline_surface.base_color = [0.5, 0.25, 0.125, 1.];
            object.material.inline_surface.metallic = 0.;
            object.material.inline_surface.roughness = 0.5;
            object
        })
        .collect();
    let mut scene = CanvasSceneSnapshot {
        objects,
        camera: Some(CanvasSceneCamera {
            position: [0., 0., 3.],
            target: Some([0.; 3]),
            rotation_degrees: [0.; 3],
            up: None,
            cull_mask: CanvasLayerMask::default_camera(),
            projection: CanvasProjection::Orthographic {
                vertical_size: 2.,
                near: 0.1,
                far: 10.,
            },
        }),
        ..Default::default()
    };
    let mut assets = RenderAssetSnapshot {
        meshes: vec![mesh],
        ..Default::default()
    };
    install(
        &mut scene,
        &mut assets,
        1,
        [[8., 4., 2., 1.], [2., 8., 4., 1.]],
    );
    (scene, assets)
}
/// receipt借真实原静态capture；换像素不改bake输入，改TRS则旧receipt必须Stale。
pub(in crate::canvas_wgpu::scene) fn install(
    scene: &mut CanvasSceneSnapshot,
    assets: &mut RenderAssetSnapshot,
    revision: u64,
    colors: [[f32; 4]; 2],
) {
    let proof = capture_lightmap_bake_source(scene, assets).unwrap().proof;
    let manifest = LightmapManifest {
        version: 1,
        hdr_path: "bake.hdr".into(),
        source_proof: proof,
        receivers: scene
            .objects
            .iter()
            .enumerate()
            .map(|(i, o)| LightmapReceiver {
                object_id: o.id.clone(),
                uv_scale: [0.5, 1.],
                uv_offset: [i as f32 * 0.5, 0.],
            })
            .collect(),
    };
    let payload = LightmapPayload::from_rgba32f(
        2,
        2,
        vec![colors[0], colors[1], colors[0], colors[1]].into(),
        manifest.clone(),
        EnvironmentMetadata::default(),
        LightmapPayloadLimits::default(),
    )
    .unwrap();
    let asset = RenderLightmapAsset::from_payload(
        "external-bake",
        revision,
        payload,
        LightmapPayloadLimits::default(),
    )
    .unwrap();
    for object in &mut scene.objects {
        object.lightmap =
            Some(CanvasLightmapBinding::from_manifest(asset.key(), &manifest, &object.id).unwrap());
    }
    assets.lightmaps = vec![asset];
}
