//! 材质来源、共享引用和失败原子性；只检查真实生产表，不以模块名证明能力。

use super::super::instance_buffers::InstanceBuffers;
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::production::{RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialSurface};

fn apply(renderer: &mut WgpuCanvasRenderer, updates: Vec<CanvasInstanceUpdate>) {
    let base_revision = renderer.scene_revision();
    renderer
        .apply_instance_delta(&CanvasInstanceDelta {
            base_revision,
            revision: base_revision + 1,
            updates,
        })
        .unwrap();
}

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实 GPU：命名材质优先，参数交换/共享合并后退役槽位可重用"]
fn named_material_and_shared_parameter_reference_lifetimes_remain_correct() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let named = RenderMaterialSurface {
        base_color: [0.1, 0.7, 0.4, 1.0],
        unlit: true,
        ..Default::default()
    };
    renderer.set_assets(&RenderAssetSnapshot {
        materials: vec![RenderMaterialAsset {
            named_parameters: Default::default(),
            program: None,
            key: "named".into(),
            revision: 1,
            label: "命名材质".into(),
            surface: named,
            textures: Default::default(),
        }],
        ..Default::default()
    });
    let mut scene = CanvasSceneSnapshot {
        objects: (0..4)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position[0] = (i as f32 - 1.5) * 2.0;
                object.cast_shadows = false;
                object.material.inline_surface.unlit = true;
                object
            })
            .collect(),
        ..Default::default()
    };
    scene.objects[3].material.slots.push("named".into());
    renderer.set_scene(&scene);
    let original = image(&mut renderer, &device, &queue);
    let edited = RenderMaterialSurface {
        base_color: [0.7, 0.1, 0.3, 1.0],
        unlit: true,
        ..Default::default()
    };
    apply(
        &mut renderer,
        vec![CanvasInstanceUpdate {
            object_id: "part-3".into(),
            material_surface: Some(edited.clone()),
            ..Default::default()
        }],
    );
    assert_eq!(image(&mut renderer, &device, &queue), original);
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    let default = scene.objects[0].material.inline_surface.clone();
    for (index, surface) in [
        (0, edited.clone()),
        (1, edited.clone()),
        (2, edited.clone()),
    ] {
        apply(
            &mut renderer,
            vec![CanvasInstanceUpdate {
                object_id: format!("part-{index}"),
                material_surface: Some(surface.clone()),
                ..Default::default()
            }],
        );
        scene.objects[index].material.inline_surface = surface;
        render_frame(&mut renderer, &device, &queue);
        let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
            unreachable!()
        };
        tables.test_material_invariants();
    }
    assert_eq!(renderer.diagnostics().resident_material_parameters, 2);
    let memory = renderer
        .diagnostics()
        .scene_buffer_memory
        .material_parameter_capacity_bytes;
    // 默认行已经无引用；一个对象拆出新值应复用空闲行，无须再扩容。
    apply(
        &mut renderer,
        vec![CanvasInstanceUpdate {
            object_id: "part-0".into(),
            material_surface: Some(default.clone()),
            ..Default::default()
        }],
    );
    scene.objects[0].material.inline_surface = default.clone();
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().copied_material_parameter_bytes, 0);
    assert_eq!(
        renderer
            .diagnostics()
            .scene_buffer_memory
            .material_parameter_capacity_bytes,
        memory
    );
    // 在同一事务内交换已有参数，引用计数不能误回收任一行。
    apply(
        &mut renderer,
        vec![
            CanvasInstanceUpdate {
                object_id: "part-0".into(),
                material_surface: Some(edited.clone()),
                ..Default::default()
            },
            CanvasInstanceUpdate {
                object_id: "part-1".into(),
                material_surface: Some(default.clone()),
                ..Default::default()
            },
        ],
    );
    scene.objects[0].material.inline_surface = edited;
    scene.objects[1].material.inline_surface = default;
    let incremental = image(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().uploaded_material_parameter_bytes, 0);
    assert_eq!(renderer.diagnostics().uploaded_instance_bytes, 32);
    renderer.scene.instance_cache.invalidate();
    renderer.set_scene(&scene);
    assert_eq!(incremental, image(&mut renderer, &device, &queue));
}

#[test]
#[ignore = "真实 GPU：材质 Delta 超限时变换/边界/绑定/GPU 参数均不部分提交"]
fn material_delta_capacity_failure_preserves_gpu_and_instance_caches() {
    let (device, queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffer_binding_size: 256,
            max_storage_buffers_per_shader_stage: 4,
            ..Default::default()
        }),
    );
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    renderer.set_assets(&super::material_capacity::assets());
    let scene = CanvasSceneSnapshot {
        objects: (0..2)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.mesh_asset = Some("five-parameters".into());
                object.material.slots = (0..3).map(|slot| format!("material-{slot}")).collect();
                object
            })
            .collect(),
        ..Default::default()
    };
    renderer.set_scene(&scene);
    let original = image(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().resident_material_parameters, 4);
    let before = renderer.scene.mesh.instances.clone();
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        panic!("Storage")
    };
    let material_state = tables.test_material_state();
    let mut changed = scene.clone();
    changed.objects[0].position[0] = 3.0;
    changed.objects[0].selected = true;
    changed.objects[0].material.inline_surface.base_color = [0.9, 0.0, 0.0, 1.0];
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pool = crate::canvas_wgpu::uploads::FrameUploadPool::new(&device, 65536, 8);
    let mut uploads = pool.begin(&device).unwrap();
    let result = renderer.scene.update_scene_delta(
        &device,
        &mut encoder,
        &mut uploads,
        &changed,
        &std::collections::HashSet::from([0]),
        CanvasGizmoMode::Hidden,
    );
    assert!(matches!(
        result,
        Err(
            crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
                required_bytes: 320,
                max_bytes: 256,
                ..
            }
        )
    ));
    assert_eq!(renderer.scene.mesh.instances, before);
    let InstanceBuffers::SceneTables(tables) = &renderer.scene.instance_buffers else {
        unreachable!()
    };
    assert_eq!(tables.test_material_state(), material_state);
    uploads.finish(&mut encoder);
    queue.submit([encoder.finish()]);
    assert_eq!(image(&mut renderer, &device, &queue), original);
    assert_eq!(renderer.diagnostics().scene_upload_bytes(), 0);
    assert_eq!(renderer.diagnostics().material_bind_groups_created, 0);
    assert!(renderer
        .scene
        .instance_cache
        .plan(&scene, CanvasGizmoMode::Hidden)
        .unwrap()
        .writes
        .is_empty());
}
