//! Direct两局部灯与真实ready HDR IBL消费有效roughness；不以CPU伪造环境纹理。
use super::*;
use crate::production::RenderEnvironmentAsset;
use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};

pub(super) fn verify(context: &Arc<GpuContext>) {
    for hdr in [false, true] {
        let (mut scene, mut assets) = fixture::scene_assets(false, 0.5);
        scene.lights.clear();
        if hdr {
            let payload = EnvironmentPayload::from_rgba32f(
                8,
                4,
                vec![[1., 0.5, 0.25, 1.]; 32].into(),
                EnvironmentMetadata::default(),
            )
            .unwrap();
            let asset = RenderEnvironmentAsset::from_payload("e70-constant", "常量HDR", 1, payload)
                .unwrap();
            scene.environment.mode = EnvironmentMode::HdrIbl;
            scene.environment.asset_key = Some(asset.asset_key().clone());
            assets.environments.push(asset);
        } else {
            for kind in [CanvasLightKind::Point, CanvasLightKind::Spot] {
                let mut light = CanvasSceneLight::new(format!("e70-{kind:?}"), kind);
                light.position = [0., 0., 2.];
                light.direction = [0., 0., -1.];
                light.range = 5.;
                light.intensity = 1000.;
                light.spot_outer_angle_degrees = 40.;
                scene.lights.push(light);
            }
        }
        let request = fixture::request(EXTENT, RenderCanvasProfile::Game);
        let mut results = Vec::new();
        for mode in [SpecularAaMode::Disabled, SpecularAaMode::Geometric] {
            let mut renderer =
                fixture::renderer(context, &scene, &assets, mode, SceneMsaaMode::Disabled);
            let mut last = None;
            for attempt in 0..8 {
                last = Some(capture::draw(
                    &mut renderer,
                    context,
                    &request,
                    &format!("e70-lighting-hdr{hdr}-{mode:?}-{attempt}"),
                ));
                if !hdr || renderer.diagnostics().environment.ready {
                    break;
                }
            }
            if hdr {
                assert!(
                    renderer.diagnostics().environment.ready,
                    "必须真正完成HDR Cook"
                );
            }
            let result = last.unwrap();
            assert!(
                oracle::pixels(&result.hdr)
                    .iter()
                    .any(|p| p[..3].iter().any(|v| *v > 0.)),
                "必须有实际照明贡献"
            );
            if mode == SpecularAaMode::Geometric {
                oracle::roughness(&result, 0.5);
            }
            results.push(result);
        }
        assert_ne!(
            results[0].hdr, results[1].hdr,
            "有效roughness必须实际进入Direct/IBL，不能只改变附件"
        );
    }
}
