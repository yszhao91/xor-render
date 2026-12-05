//! 空间 refit/重排/取消的真正产品绘制图像，与直接入口逐字节对照。
use super::*;
use crate::canvas_scene::{CanvasGizmoMode, CanvasInstanceDelta, CanvasInstanceUpdate};

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实 GPU：空间遍历与表面/边线/工具图像、跨簇 Delta、来源重排与取消"]
fn spatial_refit_and_reorder_match_direct_images_and_keep_cancelled_updates() {
    let (device, queue) = device(true);
    let mut spatial = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    let mut direct = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_visibility: false,
            ..Default::default()
        },
    );
    let mut snapshot = CanvasSceneSnapshot {
        objects: (0..513)
            .map(|i| {
                let mut object = CanvasSceneObject::new(
                    format!("layer-{i}"),
                    if i % 3 == 0 {
                        CanvasSceneShape::Sphere
                    } else {
                        CanvasSceneShape::Cube
                    },
                );
                object.position = if i % 5 == 0 {
                    [if i == 510 { 20000.0 } else { 10000.0 }, 0.0, 0.0]
                } else {
                    [0.0, 0.0, 0.0]
                };
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color = [
                    (i % 3) as f32 * 0.4,
                    (i % 5) as f32 * 0.2,
                    (i % 7) as f32 * 0.15,
                    1.0,
                ];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    for renderer in [&mut spatial, &mut direct] {
        renderer.set_scene(&snapshot);
    }
    for style in [
        CanvasDisplayStyle::Shaded,
        CanvasDisplayStyle::ShadedEdges,
        CanvasDisplayStyle::Wireframe,
    ] {
        spatial.set_display_style(style);
        direct.set_display_style(style);
        assert_eq!(
            image(&mut spatial, &device, &queue),
            image(&mut direct, &device, &queue)
        );
    }
    for renderer in [&mut spatial, &mut direct] {
        renderer.set_display_style(CanvasDisplayStyle::ShadedEdges);
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "layer-510".into(),
                    position: Some([0.2, 0.0, 0.0]),
                    ..Default::default()
                }],
            })
            .unwrap();
    }
    assert_eq!(
        image(&mut spatial, &device, &queue),
        image(&mut direct, &device, &queue)
    );
    assert!(!spatial.diagnostics().spatial.tree_rebuilt);
    eprintln!("空间极值移入 refit：{:?}", spatial.diagnostics().spatial);
    assert!(spatial.diagnostics().spatial.uploaded_node_bytes > 0);
    assert!(
        spatial
            .diagnostics()
            .spatial
            .cpu_refit_leaf_references_tested
            < 513
    );
    assert_eq!(
        spatial.diagnostics().uploaded_vertex_bytes + spatial.diagnostics().uploaded_index_bytes,
        0
    );
    snapshot.objects[510].position = [0.2, 0.0, 0.0];
    snapshot.objects.rotate_left(17);
    for renderer in [&mut spatial, &mut direct] {
        renderer.set_scene(&snapshot);
    }
    assert_eq!(
        image(&mut spatial, &device, &queue),
        image(&mut direct, &device, &queue)
    );
    assert!(spatial.diagnostics().spatial.tree_rebuilt);
    assert!(!spatial.diagnostics().scene_mesh_rebuilt);
    // 删增复用后通过 Delta 更新，派生 CSR 不得沿用旧来源位置或对象代次。
    snapshot.objects.remove(0);
    let mut replacement = CanvasSceneObject::new("replacement", CanvasSceneShape::Cube);
    replacement.position = [10000.0, 0.0, 0.0];
    replacement.cast_shadows = false;
    snapshot.objects.insert(0, replacement);
    for renderer in [&mut spatial, &mut direct] {
        renderer.set_scene(&snapshot);
    }
    assert_eq!(
        image(&mut spatial, &device, &queue),
        image(&mut direct, &device, &queue)
    );
    for renderer in [&mut spatial, &mut direct] {
        renderer.set_gizmo_mode(CanvasGizmoMode::Move);
        let base_revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates: vec![CanvasInstanceUpdate {
                    object_id: "replacement".into(),
                    position: Some([-0.3, 0.0, 0.0]),
                    selected: Some(true),
                    ..Default::default()
                }],
            })
            .unwrap();
    }
    // 空间 CPU refit 已更新但编码未提交；下一帧必须恢复节点上传和工具绘制。
    let (_, abandoned) = super::frame_snapshots::encode(&mut spatial, &device, &queue);
    drop(abandoned);
    assert_eq!(
        image(&mut spatial, &device, &queue),
        image(&mut direct, &device, &queue)
    );
    assert!(
        spatial
            .diagnostics()
            .scene_buffer_memory
            .spatial_capacity_bytes
            > 0
    );
    render_frame(&mut spatial, &device, &queue);
    let sample = spatial.diagnostics().gpu_samples.last().unwrap();
    assert!(sample
        .kernels
        .iter()
        .any(|k| k.phase == crate::production::GpuKernelPhase::TraverseHierarchy));
}
