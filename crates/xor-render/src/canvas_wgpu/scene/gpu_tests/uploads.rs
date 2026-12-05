//! 真实 GPU 上的暂存预算、完成前隔离、取消释放与重试合同。

use super::*;
use crate::canvas_wgpu::{uploads::FrameUploadPool, CanvasRenderError};

#[test]
#[ignore = "真实 GPU：预算内完成前隔离，GPU 完成后才复用，丢弃不泄漏"]
fn staging_budget_is_bounded_and_retirement_follows_gpu_completion() {
    let (device, queue) = device(false);
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("upload budget target"),
        size: 4,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    for submitted in [false, true] {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut frame = pool.begin(&device).unwrap();
        frame.prepare(&device, 4).unwrap();
        frame.write(&mut encoder, &output, 0, &[7, 0, 0, 0]);
        assert_eq!(frame.reserved(), 65536);
        frame.finish(&mut encoder);
        drop(frame);
        let mut next = pool.begin(&device).unwrap();
        assert!(matches!(
            next.prepare(&device, 4),
            Err(CanvasRenderError::UploadBudgetExceeded {
                reserved_bytes: 65536,
                max_bytes: 65536,
                ..
            })
        ));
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
        let mut reclaimed = pool.begin(&device).unwrap();
        reclaimed.prepare(&device, 4).unwrap();
        assert_eq!(reclaimed.reserved(), 65536);
        assert_eq!(reclaimed.capacity(), 65536);
        // 尚未编码的块丢弃时立即释放，也不会进入 GPU 完成队列。
    }
}

#[test]
#[ignore = "真实 GPU：业务容量预留失败不部分提交，完成后允许重试"]
fn upload_budget_failure_preserves_scene_and_retries_after_submission() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            upload_staging_budget_bytes: 65536,
            ..Default::default()
        },
    );
    let mut scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    let pending = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    let before = renderer.scene.mesh.instances.clone();
    scene.objects[0].position[0] = 2.0;
    renderer.set_scene(&scene);
    // 未提交的帧仍持有全部 64 KiB，不能靠复用同一块绕过预算。
    let texture = pending.0.create_view(&Default::default());
    let mut rejected = device.create_command_encoder(&Default::default());
    let result = renderer.render(
        WgpuCanvasTarget {
            device: &device,
            queue: &queue,
            encoder: &mut rejected,
            color_view: &texture,
            resolve_target: None,
            format: FORMAT,
            width: 64,
            height: 64,
            sample_count: 1,
        },
        &[],
    );
    assert!(matches!(
        result,
        Err(CanvasRenderError::UploadBudgetExceeded { .. })
    ));
    assert_eq!(renderer.scene.mesh.instances, before);
    queue.submit([pending.1.finish()]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().instance_records_updated, 1);
    assert_eq!(renderer.diagnostics().upload_pool_reserved_bytes, 65536);
    let before = renderer.scene.mesh.instances.clone();
    let mut large = scene.clone();
    large.objects.extend(
        (1..10_000).map(|i| CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube)),
    );
    renderer.set_scene(&large);
    let mut rejected = device.create_command_encoder(&Default::default());
    assert!(matches!(
        renderer.render(
            WgpuCanvasTarget {
                device: &device,
                queue: &queue,
                encoder: &mut rejected,
                color_view: &texture,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[]
        ),
        Err(CanvasRenderError::UploadBudgetExceeded { .. })
    ));
    assert_eq!(
        renderer.scene.mesh.instances, before,
        "业务上传预算失败必须先于 CPU/GPU 场景提交"
    );
    renderer.set_scene(&scene);
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.scene.mesh.instances, before);
}

#[test]
#[ignore = "真实 GPU：未完成帧数有界，丢弃后自动恢复且不留下编码状态"]
fn pending_frame_limit_rejects_before_mutation_and_recovers_from_discard() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            max_pending_upload_frames: 1,
            ..Default::default()
        },
    );
    let scene = CanvasSceneSnapshot {
        objects: vec![CanvasSceneObject::new("part", CanvasSceneShape::Cube)],
        ..Default::default()
    };
    renderer.set_scene(&scene);
    let (texture, encoder) = super::frame_snapshots::encode(&mut renderer, &device, &queue);
    let view = texture.create_view(&Default::default());
    let mut rejected = device.create_command_encoder(&Default::default());
    assert_eq!(
        renderer.render(
            WgpuCanvasTarget {
                device: &device,
                queue: &queue,
                encoder: &mut rejected,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[]
        ),
        Err(CanvasRenderError::UploadFrameLimitExceeded { max_frames: 1 })
    );
    assert_eq!(renderer.diagnostics().frame_index, 1);
    drop(encoder);
    let actual = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    assert!(renderer.diagnostics().scene_mesh_rebuilt);
    let mut reference = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    reference.set_scene(&scene);
    let expected = super::image::pixels(
        &render_frame(&mut reference, &device, &queue),
        &device,
        &queue,
    );
    assert!(actual == expected, "全部帧丢弃后必须重建真实场景");
}
