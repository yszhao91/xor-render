//! 空间节点异常和容量失败必须保守恢复，不能漏绘或破坏已提交场景。
use super::visibility::read_buffer;
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实 GPU：非法子节点与循环拓扑仍精确保留本根全部有序引用"]
fn spatial_invalid_children_fall_back_without_missing_or_duplicating_draws() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    renderer.set_scene(&CanvasSceneSnapshot {
        objects: (0..513)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.scale = [0.1; 3];
                object.position = [0.0, 0.0, 0.5];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let visibility = renderer.scene.visibility.as_ref().unwrap();
    let (nodes, links_offset, node_count) = visibility.test_spatial_root_links();
    let root = ((links_offset - 64) / 48) as u32;
    let original = read_buffer(&device, &queue, nodes, links_offset, 16);
    for invalid in [[node_count + 1, original[1]], [root, root]] {
        // 一种越界节点、一种循环使局部栈/访问上限触发保守回退。
        queue.write_buffer(nodes, links_offset, bytemuck::cast_slice(&invalid));
        let mut uploads = pool.begin(&device).unwrap();
        uploads.prepare(&device, 1024).unwrap();
        let mut encoder = device.create_command_encoder(&Default::default());
        visibility.test_matrix(
            &mut encoder,
            &mut uploads,
            0,
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        );
        visibility.encode(
            &device,
            &mut encoder,
            &mut uploads,
            &renderer.scene.instance_buffers,
            &[RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                view_camera: None,
                id: "fault".into(),
                profile: RenderCanvasProfile::Scene3D,
                rect: PhysicalCanvasRect::new(0, 0, 64, 64),
                clear_color: [0.0; 4],
            }],
            None,
        );
        uploads.finish(&mut encoder);
        drop(uploads);
        queue.submit([encoder.finish()]);
        let (args, visible, _, _) = visibility.test_outputs();
        assert_eq!(
            read_buffer(&device, &queue, args, 0, 40),
            [36, 513, 0, 0, 0, 60, 513, 36, 0, 0]
        );
        assert_eq!(
            read_buffer(&device, &queue, visible, 0, 513 * 4),
            (0..513).collect::<Vec<u32>>()
        );
        let (scratch, offset, bytes) = visibility.test_spatial_stats(0);
        let stats = read_buffer(&device, &queue, scratch, offset, bytes);
        assert_eq!(
            stats
                .as_chunks::<4>()
                .0
                .iter()
                .map(|row| row[3])
                .sum::<u32>(),
            1
        );
    }
}

#[test]
#[ignore = "真实 GPU：空间节点预算失败先于场景替换，保留原场景图像与容量"]
fn spatial_capacity_failure_preserves_previous_scene_and_image() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            visibility_budget_bytes: 20_000,
            ..Default::default()
        },
    );
    let mut snapshot = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("old", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&snapshot);
    let before = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    let memory = renderer.diagnostics().scene_buffer_memory;
    snapshot.objects = (0..1000)
        .map(|i| CanvasSceneObject::new(format!("new-{i}"), CanvasSceneShape::Cube))
        .collect();
    assert!(matches!(
        renderer.scene.test_update_scene(
            &device,
            &queue,
            &snapshot,
            crate::canvas_scene::CanvasGizmoMode::Hidden
        ),
        Err(
            crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "GPU 可见性容量预算",
                ..
            }
        )
    ));
    assert_eq!(
        super::image::pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue
        ),
        before
    );
    assert_eq!(renderer.diagnostics().scene_buffer_memory, memory);
}

#[test]
#[ignore = "真实 GPU：空间遍历继续拒绝失效代次和来源命名域"]
fn spatial_generation_and_scope_keep_production_identity_contract() {
    super::object_tables::check_stale_generation_and_scope_are_rejected_by_production_shaders(true);
}

#[test]
#[ignore = "真实 GPU：空间多子网格共享身份及增量 refit 图像保持一致"]
fn spatial_multi_submesh_refit_keeps_shared_owner_and_image() {
    super::object_tables::check_submeshes_share_object_tables_and_update_only_changed_fields(true);
}

#[test]
#[ignore = "真实 GPU：三个编码帧先于提交，空间节点补丁与结构版本独立保留"]
fn spatial_three_deferred_frames_preserve_refits_and_rebuilds() {
    let (device, queue) = device(false);
    for structure in [false, true] {
        super::frame_snapshots::check_snapshots(&device, &queue, structure, true);
    }
}
