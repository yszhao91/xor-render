//! 真实上传域联合准入观察；从父测试拆分，不改变容量或断言。
use super::*;

/// 复读实际生产纯计划，只计算首准入容量；计划Drop退所有未创建资源Reservation。
pub(super) fn admission(
    renderer: &WgpuCanvasRenderer,
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> u64 {
    let textures = renderer
        .scene
        .plan_asset_upload(assets, device, CHUNK)
        .unwrap();
    let objects = renderer
        .scene
        .plan_asset_scene_resources(device, scene, renderer.gizmo_mode, &textures)
        .unwrap();
    let environment = renderer
        .scene
        .plan_environment_frame(EnvironmentPlanInputs {
            environment_replay: Default::default(),
            assets: &assets.environments,
            input: &scene.environment,
            has_renderable_views: true,
            max_chunk_bytes: CHUNK,
            base: EnvironmentPlanningBase::Current,
        })
        .unwrap();
    let lights = renderer
        .scene
        .plan_light_frame(
            device,
            scene,
            &crate::canvas_wgpu::scene::gpu_tests::view_plan::resolve(
                renderer,
                &[support::frame::request([64, 64])],
                [64, 64],
            ),
            true,
        )
        .unwrap();
    FRAME_UNIFORM_RESERVE
        + objects.staging_bytes
        + textures.staging_bytes()
        + environment.staging_bytes
        + lights.staging_bytes
}
