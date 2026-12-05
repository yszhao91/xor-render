//! 真正ready IBL与有限高采样参考；正确性和品质实测边界分别记录。
use super::*;
pub(super) fn lighting(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    use crate::production::RenderEnvironmentAsset;
    use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};
    let (mut scene, mut assets) = fixture::data(payload);
    scene.lights.clear();
    let environment = EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[1., 0.5, 0.25, 1.]; 32].into(),
        EnvironmentMetadata::default(),
    )
    .unwrap();
    let asset = RenderEnvironmentAsset::from_payload("e72-constant-hdr", "常量HDR", 1, environment)
        .unwrap();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(asset.asset_key().clone());
    assets.environments.push(asset);
    let request = fixture::request(EXTENT, RenderCanvasProfile::Game);
    let mut frames = Vec::new();
    for mode in [
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
    ] {
        let mut renderer = fixture::renderer(
            context,
            &scene,
            &assets,
            mode,
            SceneMsaaMode::Disabled,
            false,
        );
        let mut last = None;
        for attempt in 0..8 {
            last = Some(capture::draw(
                &mut renderer,
                context,
                &request,
                &format!("e72-ibl-{mode:?}-{attempt}"),
            ));
            if renderer.diagnostics().environment.ready {
                break;
            }
        }
        assert!(
            renderer.diagnostics().environment.ready,
            "必须实际完成HDR生成"
        );
        let frame = last.unwrap();
        assert!(oracle::pixels(&frame.hdr)
            .iter()
            .any(|p| p[..3].iter().any(|v| *v > 0.)));
        if mode == SpecularAaMode::GeometricAndTexture {
            oracle::roughness(&frame, 1., "e72-ibl-oracle");
        }
        frames.push(frame);
    }
    oracle::same_normals(&frames[0], &frames[1]);
    assert_ne!(
        frames[0].hdr, frames[1].hdr,
        "有效r必须进入实际IBL，而不只是附件"
    );
}
pub(super) fn high_sample(context: &Arc<GpuContext>, payload: &xor_asset::TexturePayload) {
    let (scene, assets) = fixture::data(payload);
    let mut high = fixture::renderer(
        context,
        &scene,
        &assets,
        SpecularAaMode::Disabled,
        SceneMsaaMode::Disabled,
        false,
    );
    let high = capture::draw(
        &mut high,
        context,
        &fixture::request(EXTENT.map(|v| v * SCALE), RenderCanvasProfile::Game),
        "e72-high8x-independent",
    );
    let reference = oracle::high_reference(&high);
    let mut errors = Vec::new();
    for mode in [
        SpecularAaMode::Geometric,
        SpecularAaMode::GeometricAndTexture,
    ] {
        let mut renderer = fixture::renderer(
            context,
            &scene,
            &assets,
            mode,
            SceneMsaaMode::Disabled,
            false,
        );
        let actual = capture::draw(
            &mut renderer,
            context,
            &fixture::request(EXTENT, RenderCanvasProfile::Game),
            &format!("e72-high-sample-{mode:?}"),
        );
        let error = oracle::error(&actual.hdr, &reference);
        assert!(error.is_finite());
        errors.push(error);
    }
    json(
        "e72-finite-quality",
        serde_json::json!({"scale":SCALE,"mae_geometric":errors[0],
        "mae_geometric_texture":errors[1],"scope":"固定128²四方向法线/方向灯，独立8×未过滤生产GPUbox参考；核正确性按独立r黄金，品质误差仅实测，不保证任意BRDF或每相位改善，不推FPS"}),
    );
}
