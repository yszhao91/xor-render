//! 实际重复 Compute 分派验证有界查询、参数正确性与未提交查询恢复。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;
use crate::production::{GpuKernelPhase, ProductionPass};

#[test]
#[ignore = "真实 GPU：256 个 kernel 查询上限及取消回收；不得停止实际分派"]
fn bounded_kernel_queries_and_cancelled_frames_preserve_actual_compute() {
    let (device, queue) = device(true);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    renderer.set_scene(&CanvasSceneSnapshot {
        objects: (0..257)
            .map(|i| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{i}"), CanvasSceneShape::Cube);
                object.scale = [0.1; 3];
                object.position = [if i % 2 == 0 { 0.0 } else { 100.0 }, 0.0, 0.5];
                object.cast_shadows = false;
                object
            })
            .collect(),
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    let mut pool = FrameUploadPool::new(&device, 65536, 8);
    let visibility = renderer.scene.visibility.as_ref().unwrap();
    let requests = [RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "bounded-query".into(),
        profile: RenderCanvasProfile::Scene3D,
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        clear_color: [0.0; 4],
    }];
    let mut timer = super::super::gpu_timing::GpuFrameTimer::new(&device);
    for frame in 1..=3 {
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
        timer.begin_frame(
            &device,
            &queue,
            &mut encoder,
            frame,
            &[ProductionPass::GpuVisibility],
        );
        timer.begin_pass(&mut encoder, 0);
        let repeats = if frame == 1 { 65 } else { 1 };
        let mut dispatches = 0;
        for _ in 0..repeats {
            dispatches += visibility
                .encode(
                    &device,
                    &mut encoder,
                    &mut uploads,
                    &renderer.scene.instance_buffers,
                    &requests,
                    Some(&mut timer),
                )
                .compute_dispatches;
        }
        assert_eq!(dispatches, repeats * 4);
        timer.end_pass(&mut encoder, 0);
        timer.end_frame(&mut encoder);
        uploads.finish(&mut encoder);
        drop(uploads);
        if frame == 2 {
            // 丢弃已写入查询/映射的整个命令；下帧必须回收，不发布 frame=2。
            drop(encoder);
            continue;
        }
        queue.submit([encoder.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .unwrap();
        timer.collect_ready_results(&device);
        let samples = timer.take_samples();
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].frame_index, frame);
        assert_eq!(samples[0].kernels.len(), if frame == 1 { 256 } else { 4 });
        assert_eq!(samples[0].kernels[0].phase, GpuKernelPhase::CullScan);
        assert_eq!(
            samples[0].kernels.last().unwrap().phase,
            GpuKernelPhase::WriteArguments
        );
        let (args, _, _, _) = visibility.test_outputs();
        assert_eq!(
            super::visibility::read_buffer(&device, &queue, args, 0, 40),
            [36, 129, 0, 0, 0, 60, 129, 36, 0, 0]
        );
    }
    let coverage = timer.coverage();
    assert_eq!(coverage.omitted_kernels, 4);
    assert_eq!(coverage.cancelled_frames, 1);
    assert_eq!(
        coverage.invalid_results + coverage.map_failed_frames + coverage.slot_exhausted_frames,
        0
    );
}
