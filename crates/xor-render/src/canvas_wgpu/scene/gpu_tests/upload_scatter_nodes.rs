//! 生产空间树的48 B节点补丁必须跨过实际阈值；回读全表而非只验证调度计数。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

#[test]
#[ignore = "真实 GPU：交错叶节点refit批量写入与Copy的整棵GPU树逐字一致"]
fn sparse_spatial_node_scatter_matches_copy_entire_gpu_tree() {
    let (device, queue) = device(false);
    let mut scatter = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            gpu_scatter_uploads: true,
            ..Default::default()
        },
    );
    let mut copy = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    let scene = CanvasSceneSnapshot {
        objects: (0..65537)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = [10000.0 + i as f32 * 0.02, 0.0, 0.0];
                object.scale = [0.01; 3];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    };
    for renderer in [&mut scatter, &mut copy] {
        renderer.set_scene(&scene);
        render_frame(renderer, &device, &queue);
    }
    for y in [-2.0, 3.0] {
        for renderer in [&mut scatter, &mut copy] {
            let base_revision = renderer.scene_revision();
            renderer
                .apply_instance_delta(&CanvasInstanceDelta {
                    base_revision,
                    revision: base_revision + 1,
                    updates: (0..65537)
                        .step_by(128)
                        .map(|i| CanvasInstanceUpdate {
                            object_id: format!("part-{i}"),
                            position: Some([scene.objects[i].position[0], y, 0.0]),
                            ..Default::default()
                        })
                        .collect(),
                })
                .unwrap();
            render_frame(renderer, &device, &queue);
        }
        let d = scatter.diagnostics();
        assert!(
            d.upload_scatter_dispatches >= 3,
            "Transform、Bounds及不连续空间节点均须实际批量写入"
        );
        assert!(d.spatial.uploaded_node_bytes > 0);
        let actual = scatter
            .scene
            .visibility
            .as_ref()
            .unwrap()
            .test_spatial_root_links()
            .0;
        let expected = copy
            .scene
            .visibility
            .as_ref()
            .unwrap()
            .test_spatial_root_links()
            .0;
        assert_eq!(actual.size(), expected.size());
        assert_eq!(
            super::visibility::read_buffer(&device, &queue, actual, 0, actual.size()),
            super::visibility::read_buffer(&device, &queue, expected, 0, expected.size()),
            "头部、节点AABB、链接、根与原始引用排列必须逐字一致"
        );
        eprintln!(
            "真实空间节点批量更新：dispatches={} nodes={}B copies={}",
            d.upload_scatter_dispatches,
            d.spatial.uploaded_node_bytes,
            d.frame_upload_copy_commands
        );
    }
}
