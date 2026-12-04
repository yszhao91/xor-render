//! 固定质量、正式 renderer 和 HDR Capture；不覆盖 ProductionViews。
pub(super) use super::super::target_budget::support as frame;
use super::*;
use crate::production::{RenderAssetSnapshot, RenderEnvironmentAsset};

mod cooperative;
mod mode;

pub(super) fn config() -> ProductionRendererConfig {
    let mut config = frame::config(1024 * 1024 * 1024);
    config.default_directional_light_when_empty = false;
    config.bloom.enabled = false;
    config.gpu_environment_ibl = true;
    config.environment_budget_bytes = 256 * 1024 * 1024;
    config
}

pub(super) fn renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    construct(device, scene, assets, config, true)
}

/// 保留真实生产选择；拒绝专项无合法HDR派生时不能声称合作Cook通过。
pub(super) fn renderer_unforced(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    construct(device, scene, assets, config, false)
}

fn construct(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    select_experiment: bool,
) -> WgpuCanvasRenderer {
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    if select_experiment {
        mode::apply_requested(&mut renderer, device);
    }
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}

pub(super) fn prepared(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    asset: &RenderEnvironmentAsset,
    label: &str,
) -> (
    WgpuCanvasRenderer,
    crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs,
    frame::Capture,
) {
    let (scene, assets) = fixtures::scene(asset);
    let mut renderer = renderer(device, &scene, &assets, config());
    let pending = frame::encode(&mut renderer, device, queue, [64, 64]).unwrap();
    // 在 submit/collect 之前获取完整 scratch 配对，否则 Ready 后生产应主动回收它们。
    let outputs = renderer.scene.environment.test_outputs().unwrap();
    assert!(renderer.diagnostics().environment.supported_cook);
    assert_eq!(
        renderer
            .diagnostics()
            .environment
            .cook_diffuse_lanes_per_output,
        Some(mode::expected_lanes(device)),
        "实际HDR版本必须使用显式实验模式或实际设备的精确生产策略"
    );
    assert_eq!(outputs.source_extent, [asset.width(), asset.height()]);
    assert_eq!(
        outputs.source_cube_size,
        asset.width().div_ceil(4).next_power_of_two().max(256)
    );
    assert_eq!(
        (
            outputs.prefilter_size,
            outputs.prefilter_mip_count,
            outputs.diffuse_size,
            outputs.dfg_size
        ),
        (256, 9, 32, 128)
    );
    assert_eq!(outputs.params.buffer.size(), 64);
    let actual = pending.submit(device, queue);
    save_frame(label, &actual);
    (renderer, outputs, actual)
}

pub(super) fn save_frame(label: &str, actual: &frame::Capture) {
    super::super::image::save(label, "rgba16f", &actual.hdr);
    super::super::image::save(label, "rgba", &actual.output);
}

pub(super) fn save_report(label: &str, report: serde_json::Value) {
    super::super::image::save(label, "json", &serde_json::to_vec_pretty(&report).unwrap());
    eprintln!("E36 {label} {report}");
}

pub(super) fn center(actual: &frame::Capture) -> [f64; 3] {
    let p = capture::decode(&actual.hdr)[32 * 64 + 32];
    [p[0] * 64.0, p[1] * 64.0, p[2] * 64.0]
}
