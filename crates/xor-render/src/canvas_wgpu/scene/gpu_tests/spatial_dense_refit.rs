//! 高密度CPU查询布局必须上传正确节点并被真实Raster消费；取消仍可恢复。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

fn pixels(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

#[test]
#[ignore = "真实GPU：refit查询阈值、极值移入移出、取消与完整场景图像/上传节点"]
fn dense_refit_lookup_matches_full_scene_raster_and_cancel_recovery() {
    let (device, queue) = device(false);
    let mut spatial = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            gpu_scatter_uploads: true,
            ..Default::default()
        },
    );
    let mut reference = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_visibility: false,
            ..Default::default()
        },
    );
    let mut scene = CanvasSceneSnapshot {
        objects: (0..4097)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("density-{index}"), CanvasSceneShape::Cube);
                object.position = [10000.0 + index as f32, 0.0, 0.0];
                object.scale = [0.5; 3];
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color = [
                    (index % 3) as f32 * 0.4,
                    (index % 5) as f32 * 0.2,
                    (index % 7) as f32 * 0.15,
                    1.0,
                ];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    spatial.set_scene(&scene);
    reference.set_scene(&scene);
    spatial.set_display_style(CanvasDisplayStyle::ShadedEdges);
    reference.set_display_style(CanvasDisplayStyle::ShadedEdges);
    assert_eq!(
        pixels(&mut spatial, &device, &queue),
        pixels(&mut reference, &device, &queue)
    );
    // N=4097的阈值ceil(N/16)=257；先验证两侧，再高密度取消后恢复。
    for (count, phase, cancel) in [
        (256, 0, false),
        (257, 1, false),
        (2049, 2, true),
        (2049, 3, false),
    ] {
        let updates = (0..count)
            .map(|index| {
                let position = if phase % 2 == 0 {
                    [
                        (index % 4) as f32 * 0.25 - 0.5,
                        (index % 3) as f32 * 0.15,
                        0.0,
                    ]
                } else {
                    [20000.0 + index as f32, 2.0, 0.0]
                };
                scene.objects[index].position = position;
                CanvasInstanceUpdate {
                    object_id: scene.objects[index].id.clone(),
                    position: Some(position),
                    ..Default::default()
                }
            })
            .collect();
        let base_revision = spatial.scene_revision();
        spatial
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision,
                revision: base_revision + 1,
                updates,
            })
            .unwrap();
        reference.set_scene(&scene);
        let (_, frame) = super::frame_snapshots::encode(&mut spatial, &device, &queue);
        let diagnostics = spatial.diagnostics();
        assert_eq!(
            diagnostics.spatial.cpu_refit_dense_lookup_capacity_bytes > 0,
            count >= 257
        );
        assert!(!diagnostics.scene_mesh_rebuilt && !diagnostics.spatial.tree_rebuilt);
        assert!(diagnostics.spatial.uploaded_node_bytes > 0);
        if cancel {
            drop(frame);
        } else {
            queue.submit([frame.finish()]);
        }
        assert_eq!(
            pixels(&mut spatial, &device, &queue),
            pixels(&mut reference, &device, &queue),
            "阈值两侧、移入移出和取消后的图像必须匹配完整场景"
        );
        assert_eq!(
            spatial
                .diagnostics()
                .spatial
                .cpu_refit_dense_lookup_capacity_bytes,
            0,
            "稳定/恢复帧不应重新建立密集refit查询"
        );
    }
}
