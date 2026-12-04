//! 源是公开prepared HDR，不安装测试Cube；参照使用原global IBL的同物理辐射场。
use super::*;
use crate::{
    canvas_scene::{
        CanvasReflectionProbeVolume, CanvasSceneEnvironment, CanvasSceneReflectionProbe,
        EnvironmentMode,
    },
    production::{EnvironmentUpdatePolicy, RenderAssetSnapshot, RenderEnvironmentAsset},
};
use std::sync::Arc;
use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};
pub(super) fn asset(key: &str, rgb: [f32; 3], revision: u64) -> RenderEnvironmentAsset {
    let pixels: Arc<[[f32; 4]]> = vec![[rgb[0], rgb[1], rgb[2], 1.]; 32].into();
    let payload =
        EnvironmentPayload::from_rgba32f(8, 4, pixels, EnvironmentMetadata::default()).unwrap();
    RenderEnvironmentAsset::from_payload("e93-probe", key, revision, payload).unwrap()
}
pub(super) fn scene(
    device: &wgpu::Device,
    probes: bool,
) -> (WgpuCanvasRenderer, CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::hdr_numerics::fixture();
    scene.lights.clear();
    scene.objects[0].material.inline_surface.emissive_strength = 0.;
    scene.objects[0].material.inline_surface.roughness = 0.5;
    let global = asset(
        "global",
        if probes { [0., 1., 0.] } else { [0.5, 0., 0.5] },
        1,
    );
    scene.environment = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(global.asset_key().clone()),
        ..Default::default()
    };
    assets.environments = vec![global];
    if probes {
        assets.environments.extend([
            asset("red", [1., 0., 0.], 1),
            asset("blue", [0., 0., 1.], 1),
        ]);
        for (i, volume) in [
            CanvasReflectionProbeVolume::Box {
                half_extents: [4.; 3],
            },
            CanvasReflectionProbeVolume::Sphere { radius: 4. },
        ]
        .into_iter()
        .enumerate()
        {
            let mut p = CanvasSceneReflectionProbe::assigned_hdr(
                format!("probe-{i}"),
                assets.environments[i + 1].asset_key().clone(),
                volume,
            )
            .unwrap();
            p.blend_distance = 0.;
            scene.reflection_probes.push(p);
        }
    }
    let mut config = target_budget::support::config(256 * 1024 * 1024);
    config.gpu_environment_ibl = true;
    config.environment_update_policy = EnvironmentUpdatePolicy::Bounded;
    config.default_directional_light_when_empty = false;
    config.bloom.enabled = false;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    (renderer, scene, assets)
}
pub(super) fn frame(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> target_budget::support::Capture {
    let result = target_budget::support::encode(renderer, device, queue, [64; 2])
        .unwrap()
        .submit(device, queue);
    renderer.scene.environment.collect_completed();
    result
}
pub(super) fn ready(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
) -> target_budget::support::Capture {
    for _ in 0..256 {
        let image = frame(renderer, device, queue);
        let d = renderer.scene.environment.stats();
        assert!(
            d.evaluation_count + d.sheen_evaluation_count + d.reflection_probes.evaluation_count
                <= 4_194_304
        );
        if d.ready && d.reflection_probes.pending == 0 {
            image::save(label, "rgba", &image.output);
            image::save(label, "rgba16f", &image.hdr);
            image::save(
                &format!("{label}-facts"),
                "json",
                &serde_json::to_vec(&d).unwrap(),
            );
            return image;
        }
    }
    panic!("有限256个真实submitted frame未完成同源派生");
}
