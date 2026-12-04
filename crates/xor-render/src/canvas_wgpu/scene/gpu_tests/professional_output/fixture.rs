//! 原真实来源factory和实际离屏renderer；语义camera显式保作者投影。
use super::*;
use crate::canvas::{PhysicalCanvasRect, RenderViewCamera};
use crate::canvas_scene::CanvasGizmoMode;
pub(super) const EXTENT: [u32; 2] = [43, 35];
pub(super) fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    samples: SceneMsaaMode,
    taa: TemporalAaMode,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        scene_msaa: samples,
        temporal_aa: taa,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        default_directional_light_when_empty: false,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let (mut scene, assets) = super::super::shared_surface::fixture::scene_assets();
    for object in &mut scene.objects {
        object.material.use_inline = true;
        object.material.inline_surface.emissive_color = [100000.0, 70000.0, 0.5];
    }
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer
}
pub(super) fn request(
    renderer: &WgpuCanvasRenderer,
    channels: CanvasCaptureChannels,
) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "professional-capture".into(),
        rect: PhysicalCanvasRect::new(3, 2, 37, 29),
        profile: RenderCanvasProfile::Game,
        clear_color: [0.0, 0.0, 0.0, 1.0],
        view_camera: renderer
            .scene_snapshot()
            .camera
            .map(|camera| RenderViewCamera {
                camera,
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
        auxiliary_outputs: channels.auxiliary_outputs(),
    }
}
pub(super) fn plan(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    channels: CanvasCaptureChannels,
) -> CanvasFrameCapture {
    let r = request(renderer, channels);
    renderer
        .plan_output_capture(
            context,
            CanvasCaptureRequest {
                view_id: r.id,
                rect: r.rect,
                target_extent: EXTENT,
                channels,
            },
        )
        .unwrap()
}
pub(super) fn capture(
    context: &Arc<xor_gpu::GpuContext>,
    renderer: &mut WgpuCanvasRenderer,
    channels: CanvasCaptureChannels,
    inspect: impl FnOnce(&crate::production::OutputCaptureGraph),
) -> CanvasCapturedFrame {
    let r = request(renderer, channels);
    let mut capture = plan(renderer, context, channels);
    let mut frame = context.create_frame_encoder(Some("COL06 actual single capture"));
    renderer
        .render_output_capture(&mut frame, &[r], &mut capture)
        .unwrap();
    capture.with_output_graph(inspect).unwrap();
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    capture.read_async(move |r| {
        tx.send(r).unwrap();
    });
    wait(context, Some(receipt.submission_index().clone()));
    rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap()
}
pub(super) fn wait(
    context: &Arc<xor_gpu::GpuContext>,
    submission_index: Option<wgpu::SubmissionIndex>,
) {
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
}
pub(super) fn root() -> std::path::PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let base = std::env::var_os("XOR_RENDER_TEST_EVIDENCE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let p = base.join(format!(
        "col06-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir(&p).unwrap();
    p
}
