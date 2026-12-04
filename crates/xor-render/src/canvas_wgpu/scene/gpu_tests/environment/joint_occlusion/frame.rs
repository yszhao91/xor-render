//! 查询先按本次真实帧收集；HDR捕获在生产render查询结束后，不冒充更新端到端性能。
use super::*;

pub(super) struct Frame {
    pub capture: super::super::support::frame::Capture,
    pub diagnostics: ProductionFrameDiagnostics,
    pub failures: Vec<String>,
}

pub(super) fn record(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    producer: bool,
    label: &str,
) -> Frame {
    let pending = super::super::support::frame::encode(renderer, device, queue, [64, 64])
        .unwrap_or_else(|error| {
            super::super::support::save_report(
                &format!("{label}-render-error"),
                serde_json::json!({"error": format!("{error:?}")}),
            );
            panic!("公开Canvas联合render失败: {error}");
        });
    let diagnostics = renderer.diagnostics().clone();
    let graph = renderer.scene.graph.clone();
    let actual_batch = renderer.scene.environment.graph_batch_plan();
    let capture = pending.submit(device, queue);
    super::super::support::save_frame(label, &capture);
    renderer.scene.gpu_timer.test_collect_completed(device);
    let samples = renderer.scene.gpu_timer.take_samples();
    let coverage = renderer.scene.gpu_timer.coverage();
    renderer
        .scene
        .upload_gpu_timer
        .test_collect_completed(device);
    let uploads = renderer.scene.upload_gpu_timer.take_samples();
    let upload_coverage = renderer.scene.upload_gpu_timer.coverage();
    let mut failures = contracts::verify(
        &diagnostics,
        &graph,
        actual_batch.as_ref(),
        &samples,
        producer,
    );
    failures.extend(contracts::uploads(&diagnostics, &samples, &uploads));
    for (scope, c) in [("render", coverage), ("upload", upload_coverage)] {
        if c.map_failed_frames
            + c.invalid_results
            + c.slot_exhausted_frames
            + c.cancelled_frames
            + c.omitted_kernels
            != 0
        {
            failures.push(format!("{label} {scope}查询覆盖不完整: {c:?}"));
        }
    }
    if producer {
        failures.extend(
            super::super::super::occlusion_extended::public_observation::observe(
                device, queue, renderer, label,
            ),
        );
    }
    super::super::support::save_report(
        &format!("{label}-facts"),
        serde_json::json!({
            "diagnostics":diagnostics,"compiled_graph":format!("{graph:?}"),
            "actual_environment_batch":format!("{actual_batch:?}"),
            "render_samples":samples,"render_coverage":coverage,
            "upload_samples":uploads,"upload_coverage":upload_coverage,"failures":failures,
            "timing_scope":"original production render parent ranges; HDR/raw readbacks excluded",
            "algorithm":"original samples/evaluations preserved, no cost gate in this correctness test",
        }),
    );
    let failures = failures
        .into_iter()
        .map(|error| format!("{label} {error}"))
        .collect();
    Frame {
        capture,
        diagnostics,
        failures,
    }
}
