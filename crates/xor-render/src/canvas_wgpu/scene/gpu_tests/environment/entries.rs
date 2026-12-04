//! A/F/G生产Fragment：模式、LUT/粗糙LOD实际消费及三入口共享合同。
use super::*;
use crate::canvas_scene::{CanvasSceneEnvironment, EnvironmentMode};

mod paths;
mod split_sum;

#[test]
#[ignore = "真实GPU：Disabled/强度0/黑HDR清物体间接，Preview逐像素兼容与Unlit"]
fn production_modes_and_unlit_obey_ambient_contract() {
    let (device, queue) = device(false);
    let asset = fixtures::analytic(1024, fixtures::Field::Constant([2.0; 3]), 1);
    let (mut scene, assets) = fixtures::scene(&asset);
    let mut renderer = support::renderer(&device, &scene, &assets, support::config());
    for (case, input) in [
        CanvasSceneEnvironment {
            mode: EnvironmentMode::Disabled,
            ..Default::default()
        },
        CanvasSceneEnvironment {
            intensity: 0.0,
            ..scene.environment.clone()
        },
    ]
    .into_iter()
    .enumerate()
    {
        scene.environment = input;
        renderer.set_scene(&scene);
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame(&format!("e36-modes-zero-{case}"), &actual);
        assert_eq!(support::center(&actual), [0.0; 3]);
    }
    scene.environment = CanvasSceneEnvironment::default();
    renderer.set_scene(&scene);
    let preview = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    let mut legacy_config = support::config();
    legacy_config.gpu_environment_ibl = false;
    let mut baseline = support::renderer_unforced(&device, &scene, &assets, legacy_config);
    let old = support::frame::encode(&mut baseline, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    support::save_frame("e36-preview-enabled", &preview);
    support::save_frame("e36-preview-legacy-config", &old);
    assert_eq!(preview, old, "Preview必须保持既有生产逐像素图像");
    scene.objects[0].material.inline_surface.unlit = true;
    scene.objects[0].material.inline_surface.base_color = [1.5, 0.75, 0.375, 1.0];
    for mode in [
        EnvironmentMode::Preview,
        EnvironmentMode::Disabled,
        EnvironmentMode::HdrIbl,
    ] {
        scene.environment.mode = mode;
        scene.environment.asset_key = Some(asset.asset_key().clone());
        renderer.set_scene(&scene);
        let actual = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        support::save_frame(&format!("e36-unlit-{mode:?}"), &actual);
        assert_eq!(support::center(&actual), [1.5, 0.75, 0.375]);
    }
}
