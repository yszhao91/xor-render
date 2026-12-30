//! 实际帧计数与延迟时间戳回读合同。
use super::*;
mod vertex_fetch;
#[test]
#[ignore = "真实 GPU 专项：cargo test -p xor-render --features wgpu-backend gpu_tests -- --ignored --nocapture"]
fn actual_pass_stats_and_delayed_gpu_samples_follow_encoded_frames() {
    let (device, queue) = device(true);
    let mut renderer = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            shadow_quality: ShadowQuality::Low,
            ..Default::default()
        },
    );
    assert_eq!(
        renderer.diagnostics().gpu_timing,
        crate::production::GpuTimingStatus::Pending
    );
    let mut object = CanvasSceneObject::new("cube", CanvasSceneShape::Cube);
    object.cast_shadows = false;
    renderer.set_scene(&CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    });
    render_frame(&mut renderer, &device, &queue);
    let first = renderer.diagnostics().clone();
    assert_eq!(first.frame_index, 1);
    let sequence = first
        .cpu_pass_timings
        .iter()
        .map(|t| t.pass)
        .collect::<Vec<_>>();
    assert_eq!(
        sequence,
        [
            ProductionPass::SceneUpload,
            ProductionPass::GpuVisibility,
            ProductionPass::LocalLightTiles,
            ProductionPass::ShadowMap,
            ProductionPass::HdrForward,
            ProductionPass::BloomExtract,
            ProductionPass::BloomBlurHorizontal,
            ProductionPass::BloomBlurVertical,
            ProductionPass::Tonemap,
        ]
    );
    assert_eq!(first.cpu_pass_timings[2].work.compute_dispatches, 0);
    assert_eq!(first.cpu_pass_timings[1].work.compute_dispatches, 1);
    assert_eq!(first.work.indirect_indexed_draw_calls, 2);
    assert!(first.gpu_samples.is_empty());
    assert_eq!(first.uploaded_instance_bytes, 112 + 16 + 16 + 48);
    assert_eq!(first.cpu_pass_timings[1].work.draw_calls, 0);
    // HDR: sky + 表面 + 边线；Bloom 三次 + Tonemap，不包含无投影物的 draw。
    assert_eq!(first.draw_calls, 7);
    assert_eq!(first.triangles, 5); // CPU 只知道直接绘制的全屏三角，间接表面数未回读。
    assert_eq!(first.work.submitted_lines, 0); // GPU 间接边线数量未回读。
    renderer.set_display_style(CanvasDisplayStyle::Wireframe);
    render_frame(&mut renderer, &device, &queue);
    let second = renderer.diagnostics();
    assert_eq!(second.frame_index, 2);
    assert_eq!(second.scene_upload_bytes(), 0);
    assert_eq!(second.draw_calls, 6);
    assert_eq!(second.work.compute_dispatches, 1); // 纯线框仍消费 GPU 可见段。
    assert_eq!(second.triangles, 5);
    assert_eq!(second.gpu_samples.len(), 1);
    let gpu = &second.gpu_samples[0];
    assert_eq!(gpu.frame_index, 1);
    assert_eq!(gpu.kernels.len(), 1);
    assert_eq!(
        gpu.kernels[0].phase,
        crate::production::GpuKernelPhase::CullScatterArguments
    );
    assert!(gpu
        .kernels
        .iter()
        .all(|kernel| kernel.view_index == 0 && kernel.duration_ms.is_finite()));
    assert_eq!(
        gpu.passes
            .iter()
            .map(|sample| sample.pass)
            .collect::<Vec<_>>(),
        first.passes
    );
    assert!(gpu
        .passes
        .iter()
        .any(|p| p.pass == ProductionPass::HdrForward));
    assert!(gpu.total_ms.is_finite());
    assert!(gpu.passes.iter().all(|sample| sample.duration_ms >= 0.0));
    assert!(
        gpu.passes
            .iter()
            .map(|sample| sample.duration_ms)
            .sum::<f64>()
            <= gpu.total_ms + 1e-6
    );
    render_frame(&mut renderer, &device, &queue);
    assert_eq!(renderer.diagnostics().gpu_samples[0].frame_index, 2);
    assert_eq!(
        renderer.diagnostics().gpu_timing_coverage.map_failed_frames,
        0
    );
    assert_eq!(
        renderer.diagnostics().gpu_timing_coverage.invalid_results,
        0
    );
}

#[test]
#[ignore = "真实 GPU 专项，验证不请求 timestamp 的兼容设备路径"]
fn device_without_queries_keeps_cpu_stats_and_reports_unavailable() {
    let (device, queue) = device(false);
    let mut renderer = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    render_frame(&mut renderer, &device, &queue);
    let diagnostics = renderer.diagnostics();
    assert!(!diagnostics.capabilities.gpu_timestamps);
    assert!(diagnostics.gpu_samples.is_empty());
    assert!(!diagnostics.cpu_pass_timings.is_empty());
    assert_eq!(
        diagnostics.gpu_timing,
        crate::production::GpuTimingStatus::Unavailable
    );
}
