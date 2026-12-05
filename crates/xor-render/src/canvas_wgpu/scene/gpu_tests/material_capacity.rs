//! 多子网格材质索引与参数表容量失败的原子性。

use super::super::instance_buffers::InstanceBuffers;
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::{
    RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialSurface, RenderMeshAsset,
    RenderMeshVertex, RenderSubmesh,
};

pub(super) fn assets() -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        meshes: vec![RenderMeshAsset {
            animation: None,
            uv1: None,
            key: "five-parameters".into(),
            revision: 1,
            vertices: [[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]]
                .into_iter()
                .map(|position| RenderMeshVertex {
                    position,
                    normal: [0.0, 0.0, 1.0],
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                })
                .collect::<Vec<_>>()
                .into(),
            indices: [0, 1, 2].repeat(5).into(),
            submeshes: (0..5)
                .map(|slot| RenderSubmesh {
                    primitive: Default::default(),
                    volume_transform: None,
                    uv1_available: false,
                    tangent_tex_coord: 0,
                    edge_indices: None,
                    index_start: slot * 3,
                    index_count: 3,
                    material_slot: slot,
                    default_material: None,
                })
                .collect(),
        }],
        materials: (0..5)
            .map(|i| RenderMaterialAsset {
                named_parameters: Default::default(),
                program: None,
                key: format!("material-{i}"),
                revision: 1,
                label: format!("材质 {i}"),
                surface: RenderMaterialSurface {
                    base_color: [i as f32 / 5.0, 0.4, 0.8, 1.0],
                    double_sided: true,
                    ..Default::default()
                },
                textures: Default::default(),
            })
            .collect(),
        ..Default::default()
    }
}

fn scene(distinct: bool) -> CanvasSceneSnapshot {
    let mut object = CanvasSceneObject::new("part", CanvasSceneShape::Cube);
    object.mesh_asset = Some("five-parameters".into());
    object.material.slots = (0..5)
        .map(|i| format!("material-{}", if distinct { i } else { 0 }))
        .collect();
    CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    }
}

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实 GPU：同对象多个材质子网格共享身份，独立参数与 Uniform 图像一致"]
fn material_submeshes_share_identity_and_pull_different_parameter_rows() {
    let (device, queue) = device(false);
    let (attribute_device, attribute_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    let mut storage = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut fallback = WgpuCanvasRenderer::new(&attribute_device, FORMAT, 1);
    let assets = assets();
    storage.set_assets(&assets);
    fallback.set_assets(&assets);
    storage.set_scene(&scene(true));
    fallback.set_scene(&scene(true));
    assert_eq!(
        image(&mut storage, &device, &queue),
        image(&mut fallback, &attribute_device, &attribute_queue)
    );
    let InstanceBuffers::SceneTables(tables) = &storage.scene.instance_buffers else {
        panic!("需要实际 Storage 入口")
    };
    let first = tables.test_reference(0);
    for draw in 1..5 {
        let reference = tables.test_reference(draw);
        assert_eq!(&reference[..3], &first[..3]);
        assert_ne!(reference[3], first[3]);
    }
    assert_eq!(storage.diagnostics().uploaded_instance_bytes, 160 + 5 * 16);
    assert_eq!(
        storage.diagnostics().uploaded_material_parameter_bytes,
        5 * 64
    );
}

#[test]
#[ignore = "真实 GPU：只有材质表超限或非有限数值时，在任何场景/表/绑定提交前拒绝"]
fn parameter_capacity_and_nonfinite_errors_preserve_all_committed_resources() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffer_binding_size: 256,
            max_storage_buffers_per_shader_stage: 4,
            ..Default::default()
        }),
    );
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    renderer.set_assets(&assets());
    renderer.set_scene(&scene(false));
    let original = image(&mut renderer, &device, &queue);
    let before = renderer.scene.mesh.material_parameters.clone();
    let result = renderer.scene.test_update_scene(
        &device,
        &queue,
        &scene(true),
        crate::canvas_scene::CanvasGizmoMode::Hidden,
    );
    assert_eq!(
        result,
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "Xor GPU Scene material parameters",
            required_bytes: 320,
            max_bytes: 256,
        })
    );
    assert_eq!(renderer.scene.mesh.material_parameters, before);
    assert_eq!(image(&mut renderer, &device, &queue), original);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    let mut invalid = scene(false);
    invalid.objects[0].material.slots.clear();
    invalid.objects[0].material.inline_surface.roughness = f32::NAN;
    assert!(matches!(
        renderer.scene.test_update_scene(
            &device,
            &queue,
            &invalid,
            crate::canvas_scene::CanvasGizmoMode::Hidden
        ),
        Err(CanvasRenderError::InvalidSceneMaterial { .. })
    ));
    assert_eq!(renderer.scene.mesh.material_parameters, before);
    assert_eq!(image(&mut renderer, &device, &queue), original);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
}
