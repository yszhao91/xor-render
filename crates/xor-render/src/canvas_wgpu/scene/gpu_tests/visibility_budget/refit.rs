//! 空间refit实际Copy/Scatter目标重放到NoRender旧host时，树与固定params Copy继续收费。
use super::{support::*, *};
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

#[test]
#[ignore = "真实GPU：线性Copy与超过真实阈值的树Scatter重放，空host最后owner仍保护旧树"]
fn no_render_replay_keeps_actual_hierarchy_copy_and_scatter_targets_alive() {
    let (device, queue) = device(false);
    for scatter in [false, true] {
        let count = if scatter { 65537 } else { 65 };
        let mut config = super::super::texture_uploads::config();
        config.gpu_visibility = true;
        config.gpu_spatial_visibility = true;
        config.gpu_scatter_uploads = scatter;
        config.max_pending_upload_frames = 16;
        let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        let mut scene = fixture(count);
        for (i, object) in scene.objects.iter_mut().enumerate().skip(1) {
            object.position = [10000.0 + i as f32 * 0.02, 0.0, 0.0];
            object.scale = [0.01; 3];
        }
        renderer.set_scene(&scene);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        settle(&mut renderer, &device);
        let before = memory(&renderer);
        let tree_bytes = before.hierarchy_capacity_bytes;
        let budget = budget(&renderer);
        let revision = renderer.scene_revision();
        renderer
            .apply_instance_delta(&CanvasInstanceDelta {
                base_revision: revision,
                revision: revision + 1,
                updates: (0..count)
                    .step_by(if scatter { 128 } else { 64 })
                    .map(|i| CanvasInstanceUpdate {
                        object_id: scene.objects[i].id.clone(),
                        position: Some([scene.objects[i].position[0], 3.0, 0.0]),
                        ..Default::default()
                    })
                    .collect(),
            })
            .unwrap();
        let original = encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        assert!(renderer.diagnostics().spatial.uploaded_node_bytes > 0);
        if scatter {
            assert!(
                renderer.diagnostics().upload_scatter_dispatches >= 3,
                "必须真正跨过Transform/Bounds/空间节点的Scatter阈值"
            );
        }
        let empty =
            encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
        let held_empty = empty.encoder.finish();
        drop(original);
        let last =
            encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
        queue.submit([last.encoder.finish()]);
        wait(&device);
        settle(&mut renderer, &device);
        assert_eq!(renderer.upload_pool.test_pending_transfer_count(), 0);
        drop(renderer);
        assert_eq!(
            budget.used_bytes(),
            tree_bytes + before.params_capacity_bytes,
            "空host只重放树与固定params Copy，不能继承其他Compute/Raster目录读者"
        );
        drop(held_empty);
        assert_eq!(budget.used_bytes(), 0);
    }
}
