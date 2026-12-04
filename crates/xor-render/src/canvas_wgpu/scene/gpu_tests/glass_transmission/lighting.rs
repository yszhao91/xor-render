//! 同完整玻璃族真正消费局部灯和已ready HDR；中心opaque背景不受灯或天空改变。
use super::*;
use crate::canvas_scene::{CanvasLightKind, CanvasSceneLight};

#[test]
#[ignore = "真实GPU：天气半球不能在全透射材质中重复增加漫反射"]
fn weather_sky_fully_transmitting_interface_preserves_opaque_background() {
    let context = super::super::shared_surface::fixture::context(false);
    let (mut scene, assets) = fixture::data();
    let config = fixture::config(SceneMsaaMode::Disabled, SpecularAaMode::Disabled);
    scene.environment.mode = EnvironmentMode::Preview;
    scene.environment.atmosphere = Some(Default::default());
    let mut renderer = fixture::renderer(&context, &scene, &assets, config);
    let glass = capture::draw(
        &mut renderer,
        &context,
        &[fixture::request()],
        "weather-glass",
    );
    let mut background = scene.clone();
    background.objects.remove(0);
    renderer.set_scene(&background);
    let reference = capture::draw(
        &mut renderer,
        &context,
        &[fixture::request()],
        "weather-background",
    );
    let expected = capture::center(&reference.hdr);
    let actual = capture::center(&glass.hdr);
    for channel in 0..3 {
        assert!(
            (actual[channel] - expected[channel]).abs()
                <= expected[channel].abs() * 2f64.powi(-9) + 2f64.powi(-23),
            "单层IOR1薄面应透过已受光背景，actual={actual:?}, expected={expected:?}"
        );
    }
    scene.objects[0].material.inline_surface.transmission = None;
    renderer.set_scene(&scene);
    let diffuse = capture::draw(
        &mut renderer,
        &context,
        &[fixture::request()],
        "weather-opaque",
    );
    assert_ne!(
        capture::center(&diffuse.hdr),
        expected,
        "不透明面须保留天空漫反射"
    );
}
pub(super) fn check(
    context: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mut config: ProductionRendererConfig,
    unlit: &capture::Capture,
) {
    let request = fixture::request();
    let mut scene = source.clone();
    // 五灯超过旧兼容Uniform四行，必须真正进入完整packed表/XY候选消费。
    scene.lights = (0..5)
        .map(|i| {
            let mut l = CanvasSceneLight::new(format!("e78-local-{i}"), CanvasLightKind::Point);
            l.position = [-0.5, 0.5, 2. + i as f32 * 0.1];
            l.range = 8.;
            l.intensity = 10.;
            l.color = [1., 0.5, 0.25];
            l
        })
        .collect();
    config.gpu_local_lights = true;
    let mut renderer = fixture::renderer(context, &scene, assets, config);
    let local = capture::draw(
        &mut renderer,
        context,
        std::slice::from_ref(&request),
        "e78-real-packed-local-reflection",
    );
    assert!(renderer.diagnostics().local_lighting.forward_plus);
    assert_eq!(renderer.diagnostics().local_lighting.source_local_lights, 5);
    assert!(renderer.diagnostics().local_lighting.compute_dispatches > 0);
    assert_ne!(
        capture::center(&local.hdr),
        capture::center(&unlit.hdr),
        "全透射仍须消费真实局部灯反射"
    );
    assert_eq!(local.normal, unlit.normal, "灯光不能伪造Surface几何属性");
    scene.lights.clear();
    let mut bank = assets.clone();
    let payload = xor_asset::EnvironmentPayload::from_rgba32f(
        8,
        4,
        vec![[1., 0.5, 0.25, 1.]; 32].into(),
        Default::default(),
    )
    .unwrap();
    let environment = crate::production::RenderEnvironmentAsset::from_payload(
        "e78-real-hdr",
        "玻璃真实IBL",
        1,
        payload,
    )
    .unwrap();
    scene.environment.mode = EnvironmentMode::HdrIbl;
    scene.environment.asset_key = Some(environment.asset_key().clone());
    bank.environments.push(environment);
    let mut renderer = fixture::renderer(context, &scene, &bank, config);
    let mut last = None;
    for attempt in 0..8 {
        last = Some(capture::draw(
            &mut renderer,
            context,
            std::slice::from_ref(&request),
            &format!("e78-ready-ibl-{attempt}"),
        ));
        if renderer.diagnostics().environment.ready {
            break;
        }
    }
    assert!(
        renderer.diagnostics().environment.ready,
        "必须执行真实HDR过滤而不是fallback Texture"
    );
    let ibl = last.unwrap();
    assert_ne!(
        capture::center(&ibl.hdr),
        capture::center(&unlit.hdr),
        "中心背景仍是相同unlit opaque，差异必须来自玻璃反射"
    );
    assert_eq!(ibl.normal, unlit.normal);
}
