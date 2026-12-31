//! 三帧不同对象先编码；取消中帧后仍重放变换/边界/选择/悬停，图像比对原Copy。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};

#[test]
#[ignore = "真实 GPU：生产GPU字段批量写入、三帧延迟及取消中帧的图像精确等同Copy"]
fn sparse_scatter_preserves_three_encoded_frames_and_cancelled_middle_truth() {
    let (device, queue) = device(false);
    let mut batched = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_scatter_uploads: true,
            gpu_spatial_visibility: true,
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
    let snapshot = fixture();
    batched.set_scene(&snapshot);
    copy.set_scene(&snapshot);
    render_frame(&mut batched, &device, &queue);
    render_frame(&mut copy, &device, &queue);
    let mut pending = Vec::new();
    let mut expected = Vec::new();
    for frame in 0..3 {
        for renderer in [&mut batched, &mut copy] {
            let base_revision = renderer.scene_revision();
            renderer
                .apply_instance_delta(&CanvasInstanceDelta {
                    base_revision,
                    revision: base_revision + 1,
                    updates: (frame..4097)
                        .step_by(4)
                        .map(|i| {
                            let mut position = snapshot.objects[i].position;
                            position[1] = 0.3 + frame as f32 * 0.3;
                            CanvasInstanceUpdate {
                                object_id: format!("part-{i}"),
                                position: Some(position),
                                selected: Some(frame == 2),
                                hovered: Some(frame < 2),
                                ..Default::default()
                            }
                        })
                        .collect(),
                })
                .unwrap();
        }
        expected.push(super::image::pixels(
            &render_frame(&mut copy, &device, &queue),
            &device,
            &queue,
        ));
        pending.push(super::frame_snapshots::encode(
            &mut batched,
            &device,
            &queue,
        ));
        // 变换和交互状态同时变化，每个对象只计一次，Copy 与 Scatter 上传量相同。
        let changed = (frame..4097).step_by(4).count() as u32;
        for renderer in [&batched, &copy] {
            let d = renderer.diagnostics();
            assert_eq!(d.instance_records_updated, changed);
            assert_eq!(d.uploaded_instance_bytes, u64::from(changed) * (112 + 48));
        }
        assert!(batched.diagnostics().upload_scatter_dispatches >= 2);
        assert!(
            batched.diagnostics().frame_upload_copy_commands < 100,
            "不能仍为每对象Transform/Bounds分别编码小Copy"
        );
        assert_eq!(
            batched.diagnostics().uploaded_vertex_bytes
                + batched.diagnostics().uploaded_index_bytes,
            0
        );
    }
    assert_ne!(expected[0], expected[1]);
    assert_ne!(expected[1], expected[2]);
    assert!(batched.diagnostics().replayed_upload_scatter_dispatches >= 4);
    let (third, third_encoder) = pending.pop().unwrap();
    let (_, abandoned) = pending.pop().unwrap();
    drop(abandoned);
    let (first, first_encoder) = pending.pop().unwrap();
    queue.submit([first_encoder.finish(), third_encoder.finish()]);
    assert_eq!(super::image::pixels(&first, &device, &queue), expected[0]);
    assert_eq!(
        super::image::pixels(&third, &device, &queue),
        expected[2],
        "中帧未提交的不同来源补丁仍必须被第三帧保留"
    );
    let current = render_frame(&mut batched, &device, &queue);
    assert_eq!(super::image::pixels(&current, &device, &queue), expected[2]);
}

/// 共享固定场景，测试结构版本替换时保持相同几何和图像基准。
pub(super) fn fixture() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..4097)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.position = if i < 3 {
                    [i as f32 - 1.0, 0.0, 0.0]
                } else {
                    [10000.0 + (i % 50) as f32, 0.0, 0.0]
                };
                object.scale = [0.6; 3];
                object.cast_shadows = false;
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color =
                    core::array::from_fn(|axis| if axis == 3 || axis == i % 3 { 1.0 } else { 0.1 });
                object
            })
            .collect(),
        ..Default::default()
    }
}
