//! 工厂帧唯一提交后读原HDR附件；原件先存，再断言，观察器不造期望值。
use super::*;
use crate::canvas_wgpu::WgpuCanvasAttachments;

pub(super) fn renderer(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    options: &RuntimeRenderOptions,
) -> WgpuCanvasRenderer {
    let mut renderer =
        WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, options.renderer_config())
            .unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(crate::canvas_scene::CanvasGizmoMode::Hidden);
    renderer.replace_assets(assets.clone());
    renderer.set_scene(scene);
    renderer
}

pub(super) fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> support::frame::Capture {
    let extent = [64, 64];
    let output = support::frame::texture(context.device(), FORMAT, extent);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E74离源HDR实际帧"));
    renderer
        .render_frame(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: extent[0],
                height: extent[1],
                sample_count: 1,
            },
            &[support::frame::request(extent)],
        )
        .unwrap();
    let hdr = super::super::super::target_budget::probe::draw(
        context.device(),
        frame.encoder_mut(),
        &renderer.scene.targets.as_ref().unwrap().hdr,
        extent,
        false,
    );
    let receipt = context.submit_frame(frame.finish()).unwrap();
    let read = |texture: &wgpu::Texture, stride| {
        support::frame::read(texture, stride, context.device(), context.queue())
    };
    let actual = support::frame::Capture {
        output: read(&output, 4),
        hdr: read(&hdr, 8),
    };
    support::save_frame(label, &actual);
    super::super::super::image::save(
        label,
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "submission":receipt.sequence(), "diagnostics":renderer.diagnostics(),
            "scope":"真正冷decode资产→原共享Context/IBL/天空；非性能或完整品质验收"
        }))
        .unwrap(),
    );
    capture::decode(&actual.hdr);
    actual
}
