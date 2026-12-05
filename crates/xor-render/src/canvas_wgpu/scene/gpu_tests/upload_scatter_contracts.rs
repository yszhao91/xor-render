//! 补丁区与 Copy 暂存共同限额，完成/取消前不能复用，能力不足必须精确降级。
use super::*;
use crate::canvas_scene::{CanvasInstanceDelta, CanvasInstanceUpdate};
use crate::canvas_wgpu::{uploads::FrameUploadPool, CanvasRenderError};

#[test]
#[ignore = "真实 GPU：GPU补丁和暂存共预算，未提交不复用，完成或取消后稳定回收"]
fn scatter_patch_budget_and_retirement_preserve_in_flight_isolation() {
    let (device, queue) = device(false);
    let mut pool = FrameUploadPool::new(&device, 262144, 8).with_scatter(&device, true);
    let target = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("in-flight sparse patch target"),
        size: 8192,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let writes = (0..256).map(|i| (i * 2, [i as u32; 3])).collect::<Vec<_>>();
    for submitted in [false, true].into_iter().cycle().take(12) {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut frame = pool.begin(&device).unwrap();
        frame.prepare(&device, 131072).unwrap();
        frame.prepare_scatter(&device, 131072);
        assert_eq!(frame.scatter_capacity(), 131072);
        assert_eq!(frame.reserved(), 262144);
        assert!(frame.write_scattered(&mut encoder, &target, 0, &writes));
        frame.finish(&mut encoder);
        drop(frame);
        let mut next = pool.begin(&device).unwrap();
        assert!(matches!(
            next.prepare(&device, 131072),
            Err(CanvasRenderError::UploadBudgetExceeded { .. })
        ));
        next.prepare_scatter(&device, 131072);
        assert_eq!(next.scatter_capacity(), 0, "未提交帧仍保留GPU补丁版本");
        drop(next);
        if submitted {
            queue.submit([encoder.finish()]);
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(30)),
                })
                .unwrap();
        } else {
            drop(encoder);
        }
    }
    let mut reclaimed = pool.begin(&device).unwrap();
    reclaimed.prepare(&device, 131072).unwrap();
    reclaimed.prepare_scatter(&device, 131072);
    assert_eq!(reclaimed.scatter_capacity(), 131072);
    assert_eq!(reclaimed.reserved(), 262144, "重复提交和取消不得累积容量");
}

#[test]
#[ignore = "真实 GPU：没有Compute Storage或派发能力仍精确使用原Copy"]
fn unavailable_scatter_capabilities_keep_copy_truth() {
    for limits in [
        wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_workgroups_per_dimension: 0,
            ..Default::default()
        },
    ] {
        let (device, queue) = device_with_limits(false, Some(limits));
        super::upload_scatter::check::<3>(&device, &queue, 4097, 128 * 1024 * 1024, false);
    }
}

#[test]
#[ignore = "真实 GPU：旧目标的Scatter重放跨结构替换不能覆盖新版本，取消首帧后仍保持图像"]
fn scatter_replay_keeps_old_targets_alive_across_scene_replacement() {
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        gpu_scatter_uploads: true,
        gpu_spatial_visibility: true,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    let mut reference = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    let mut scene = super::upload_scatter_frames::fixture();
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    let mut pending = Vec::new();
    let mut expected = Vec::new();
    for frame in 0..3 {
        if frame == 1 {
            // 重排、删除及替换形状强制新GPU资源版本；后续补丁不能引用旧槽位。
            scene.objects.remove(0);
            scene.objects.reverse();
            let object = scene.objects.iter_mut().find(|o| o.id == "part-1").unwrap();
            object.shape = CanvasSceneShape::Sphere;
            object.scale = [1.2; 3];
            renderer.set_scene(&scene);
        } else {
            let updates = scene
                .objects
                .iter_mut()
                .enumerate()
                .filter(|(i, _)| i % 4 == 0)
                .map(|(_, object)| {
                    object.position[1] = 0.4 + frame as f32 * 0.3;
                    CanvasInstanceUpdate {
                        object_id: object.id.clone(),
                        position: Some(object.position),
                        selected: Some(true),
                        ..Default::default()
                    }
                })
                .collect();
            let base_revision = renderer.scene_revision();
            renderer
                .apply_instance_delta(&CanvasInstanceDelta {
                    base_revision,
                    revision: base_revision + 1,
                    updates,
                })
                .unwrap();
        }
        reference.set_scene(&scene);
        // 选择状态也是场景真值，不能只在被测Delta里变更。
        if frame != 1 {
            for (i, object) in scene.objects.iter_mut().enumerate() {
                if i % 4 == 0 {
                    object.selected = true;
                }
            }
            reference.set_scene(&scene);
        }
        expected.push(super::image::pixels(
            &render_frame(&mut reference, &device, &queue),
            &device,
            &queue,
        ));
        pending.push(super::frame_snapshots::encode(
            &mut renderer,
            &device,
            &queue,
        ));
        if frame != 1 {
            assert!(renderer.diagnostics().upload_scatter_dispatches >= 2);
        }
    }
    let (third, third_encoder) = pending.pop().unwrap();
    let (second, second_encoder) = pending.pop().unwrap();
    drop(pending.pop().unwrap());
    queue.submit([second_encoder.finish(), third_encoder.finish()]);
    assert_eq!(super::image::pixels(&second, &device, &queue), expected[1]);
    assert_eq!(super::image::pixels(&third, &device, &queue), expected[2]);
    assert_eq!(
        super::image::pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue
        ),
        expected[2]
    );
}
