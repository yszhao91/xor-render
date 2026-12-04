//! 固定四个亚像素相位；所有低图与独立8×未过滤GPU积分先保全，再判断品质门。
use super::*;
pub(super) fn verify(context: &Arc<GpuContext>) {
    let mut disabled_error = 0.;
    let mut geometric_error = 0.;
    let mut metrics = Vec::new();
    let mut peaks = [Vec::new(), Vec::new()];
    for (index, phase) in [0., 0.25, 0.5, 0.75].into_iter().enumerate() {
        let (scene, assets) = fixture::scene_assets(false, phase);
        let request = fixture::request(EXTENT, RenderCanvasProfile::Game);
        let mut disabled = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Disabled,
            SceneMsaaMode::Disabled,
        );
        let mut geometric = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Geometric,
            SceneMsaaMode::Disabled,
        );
        let mut high = fixture::renderer(
            context,
            &scene,
            &assets,
            SpecularAaMode::Disabled,
            SceneMsaaMode::Disabled,
        );
        let high = capture::draw(
            &mut high,
            context,
            &fixture::request(EXTENT.map(|v| v * SCALE), RenderCanvasProfile::Game),
            &format!("e70-phase{index}-reference8x"),
        );
        let reference = oracle::downsample(&high);
        let disabled = capture::draw(
            &mut disabled,
            context,
            &request,
            &format!("e70-phase{index}-disabled"),
        );
        let geometric = capture::draw(
            &mut geometric,
            context,
            &request,
            &format!("e70-phase{index}-geometric"),
        );
        oracle::roughness(&geometric, phase);
        let a = oracle::error(&disabled.hdr, &reference);
        let b = oracle::error(&geometric.hdr, &reference);
        disabled_error += a;
        geometric_error += b;
        for (peaks, frame) in peaks.iter_mut().zip([&disabled, &geometric]) {
            peaks.push(
                oracle::pixels(&frame.hdr)
                    .iter()
                    .map(|p| p[0])
                    .fold(0., f64::max),
            );
        }
        metrics.push(serde_json::json!({"phase":phase,"disabled_mae_hdr":a,"geometric_mae_hdr":b}));
    }
    let peak_span = |p: &[f64]| {
        p.iter().copied().fold(0., f64::max) - p.iter().copied().fold(f64::INFINITY, f64::min)
    };
    json(
        "e70-high-sample-quality",
        serde_json::json!({"phases":metrics,"reference_scale":SCALE,
        "disabled_peak_hdr":peaks[0],"geometric_peak_hdr":peaks[1],
        "disabled_mean_mae_hdr":disabled_error/4.,"geometric_mean_mae_hdr":geometric_error/4.,
        "scope":"有限金属法线梯度、方向灯；8×GPUbox非解析连续积分，不推导FPS、纹理variance或所有材质品质"}),
    );
    assert!(
        geometric_error < disabled_error,
        "四相位过滤应更接近独立8×生产GPU面积参考"
    );
    assert!(
        peak_span(&peaks[1]) < peak_span(&peaks[0]),
        "实际高光峰的相位变化应下降"
    );
}
