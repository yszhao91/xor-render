//! 只调用正式HDR导入和环境计划，不安装测试Cube冒充active source。
use super::*;
use crate::{
    canvas_scene::{CanvasSceneEnvironment, EnvironmentMode},
    canvas_wgpu::scene::environment::{
        EnvironmentPlanInputs, EnvironmentPlanningBase, SheenEnvironmentPlan,
    },
    production::{EnvironmentUpdatePolicy, RenderAssetSnapshot, RenderEnvironmentAsset},
};
use std::sync::Arc;
use xor_asset::importers::environment::{EnvironmentMetadata, EnvironmentPayload};

pub(super) fn asset(rgb: [f32; 3], revision: u64) -> RenderEnvironmentAsset {
    let pixels: Arc<[[f32; 4]]> = vec![[rgb[0], rgb[1], rgb[2], 1.0]; 32].into();
    let payload =
        EnvironmentPayload::from_rgba32f(8, 4, pixels, EnvironmentMetadata::default()).unwrap();
    RenderEnvironmentAsset::from_payload("e80-sheen", "actual-source", revision, payload).unwrap()
}
pub(super) fn renderer(
    device: &wgpu::Device,
) -> (WgpuCanvasRenderer, CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, mut assets) = super::super::hdr_numerics::fixture();
    scene.lights.clear();
    scene.objects[0].material.inline_surface.emissive_strength = 0.0;
    let source = asset([0.25, 0.5, 1.0], 1);
    scene.environment = CanvasSceneEnvironment {
        mode: EnvironmentMode::HdrIbl,
        asset_key: Some(source.asset_key().clone()),
        ..Default::default()
    };
    assets.environments = vec![source];
    let mut config = super::super::target_budget::support::config(256 * 1024 * 1024);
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
pub(super) fn ready_source(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &RenderEnvironmentAsset,
    label: &str,
) {
    for _ in 0..128 {
        let pending =
            super::super::target_budget::support::encode(renderer, device, queue, [64; 2]).unwrap();
        let image = pending.submit(device, queue);
        renderer.scene.environment.collect_completed();
        let diagnostics = renderer.scene.environment.stats();
        let matched = diagnostics.update.as_ref().is_some_and(|u| {
            u.candidate.is_none()
                && u.active.as_ref().is_some_and(|a| {
                    a.revision == source.revision() && a.content_id == source.content_id()
                })
        });
        if renderer.scene.environment.test_outputs().is_some() && diagnostics.ready && matched {
            super::super::image::save(label, "rgba", &image.output);
            super::super::image::save(label, "rgba16f", &image.hdr);
            return;
        }
    }
    panic!("原Bounded HDR必须在有限128次实际frame内Ready");
}
pub(super) fn plan(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    assets: &RenderAssetSnapshot,
    scene: &CanvasSceneSnapshot,
    demand: bool,
) -> SheenEnvironmentPlan {
    let uploads = renderer.upload_pool.begin(device).unwrap();
    let original = renderer
        .scene
        .environment
        .plan(EnvironmentPlanInputs {
            assets: &assets.environments,
            input: &scene.environment,
            has_renderable_views: true,
            max_chunk_bytes: uploads.max_chunk_bytes(),
            base: EnvironmentPlanningBase::Current,
            environment_replay: uploads.environment_replay_snapshot(),
        })
        .unwrap();
    renderer
        .scene
        .environment
        .plan_sheen_environment(&original, demand, true)
        .unwrap()
}
pub(super) fn encode(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    plan: SheenEnvironmentPlan,
) -> (
    wgpu::CommandEncoder,
    crate::canvas_wgpu::scene::environment::SheenCookExecution,
) {
    if let Some(stage) = renderer.scene.environment.stage_sheen_programs(&plan) {
        assert_eq!(stage.pipeline_count(), 2);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let prepared = stage.prepare(device);
        let error = pollster::block_on(validation.pop());
        assert!(error.is_none(), "Charlie真实Device程序失败: {error:?}");
        renderer.scene.environment.publish_sheen_programs(prepared);
    }
    renderer
        .scene
        .environment
        .commit_sheen_environment(device, plan);
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = renderer.upload_pool.begin(device).unwrap();
    let actual = renderer
        .scene
        .environment
        .encode_sheen_environment(&mut encoder, &mut uploads);
    uploads.finish(&mut encoder);
    (encoder, actual)
}
pub(super) fn finish(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    assets: &RenderAssetSnapshot,
    scene: &CanvasSceneSnapshot,
) -> Vec<u64> {
    let mut evaluations = Vec::new();
    for _ in 0..32 {
        renderer.scene.environment.collect_completed();
        if renderer
            .scene
            .environment
            .sheen_binding_snapshot()
            .is_some_and(|s| s.ready)
        {
            return evaluations;
        }
        let plan = plan(renderer, device, assets, scene, true);
        assert!(plan.cook_required());
        let work = plan.evaluation_count();
        assert!(work > 0 && work <= 4_194_304);
        let (encoder, actual) = encode(renderer, device, plan);
        assert_eq!(actual.evaluation_count, work);
        evaluations.push(work);
        queue.submit([encoder.finish()]);
        capture::wait(device);
    }
    panic!("Charlie有限分批未完成");
}
