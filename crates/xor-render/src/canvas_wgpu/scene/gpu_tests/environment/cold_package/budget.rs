//! 冷包保留作者零环境额度；实际帧明确拒绝，不把预览图伪装成HDR成功。
use super::*;
use crate::canvas_wgpu::WgpuCanvasAttachments;

pub(super) fn reject_zero(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    options: &RuntimeRenderOptions,
) {
    let mut config = options.renderer_config();
    config.environment_budget_bytes = 0;
    let options = RuntimeRenderOptions::new(config).unwrap();
    let encoded =
        encode_render_asset_package(assets, &options, RenderAssetPackageLimits::default()).unwrap();
    let loaded = decode_render_asset_package(
        encoded.metadata(),
        encoded.payload(),
        RenderAssetPackageLimits::default(),
    )
    .unwrap();
    assert_eq!(loaded.options.renderer_config().environment_budget_bytes, 0);
    let mut renderer = io::renderer(context, scene, &loaded.assets, &loaded.options);
    let account = renderer.scene.environment.test_budget();
    let output = support::frame::texture(context.device(), FORMAT, [64, 64]);
    let view = output.create_view(&Default::default());
    let mut frame = context.create_frame_encoder(Some("E74作者零环境预算拒绝"));
    let error = renderer
        .render_frame(
            &mut frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[support::frame::request([64, 64])],
        )
        .unwrap_err();
    assert!(matches!(
        error,
        CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "环境照明资源",
            ..
        }
    ));
    assert_eq!((account.used_bytes(), account.limit_bytes()), (0, 0));
    super::super::super::image::save(
        "e74-cold-hdr-zero-budget",
        "json",
        &serde_json::to_vec_pretty(&serde_json::json!({
            "actual_error":error.to_string(),"used":account.used_bytes(),
            "limit":account.limit_bytes(),"submitted":false
        }))
        .unwrap(),
    );
}
