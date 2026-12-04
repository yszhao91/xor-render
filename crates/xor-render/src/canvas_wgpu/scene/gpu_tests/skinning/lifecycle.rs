//! 真封套A/B/取消/NoRender与强观察者末退款；不拿编码时当前pose当已提交previous。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
pub(super) fn check(context: &Arc<GpuContext>) {
    let (scene, assets) = fixture::scene(false);
    let requests = fixture::requests(&scene);
    let mut renderer = fixture::renderer(context, &scene, &assets, SceneMsaaMode::Disabled, 0);
    let geometry = renderer.scene.geometry_pages.budget().clone();
    let tables = renderer.scene.instance_buffers.resource_budget().clone();
    let targets = renderer.scene.target_budget.clone();
    let staging = renderer.upload_pool.test_reserved_owner();
    let first = draw(&mut renderer, context, &requests, "e79-life-bind");
    oracle::motion(&first, 0., false);
    fixture::pose(&mut renderer, &assets, 1, [0.125, 0.], false);
    let s = draw(&mut renderer, context, &requests, "e79-life-s");
    oracle::motion(&s, 0.125, true);
    fixture::pose(&mut renderer, &assets, 2, [0.25, 0.], false);
    let a = capture::encode(&mut renderer, context, &requests).unwrap();
    let held_a = renderer.scene.test_skin_snapshot().unwrap();
    assert!(!held_a.ready());
    fixture::pose(&mut renderer, &assets, 3, [0.375, 0.], false);
    let b = capture::encode(&mut renderer, context, &requests).unwrap();
    let held_b = renderer.scene.test_skin_snapshot().unwrap();
    assert_ne!(held_a.vertices(0).0, held_b.vertices(0).0);
    let a = capture::submit(a, context, "e79-life-held-a");
    oracle::motion(&a, 0.125, true);
    assert!(held_a.ready());
    let b = capture::submit(b, context, "e79-life-held-b");
    oracle::motion(&b, 0.125, true);
    assert!(held_b.ready());
    assert!(a.submission < b.submission);
    drop((held_a, held_b));
    fixture::pose(&mut renderer, &assets, 4, [0.5, 0.], false);
    let cancelled = capture::encode(&mut renderer, context, &requests).unwrap();
    let held_cancelled = renderer.scene.test_skin_snapshot().unwrap();
    fixture::pose(&mut renderer, &assets, 5, [0.625, 0.], false);
    let kept = capture::encode(&mut renderer, context, &requests).unwrap();
    let before = renderer.scene.temporal_submitted_sequence();
    drop(cancelled);
    assert!(!held_cancelled.ready());
    assert_eq!(renderer.scene.temporal_submitted_sequence(), before);
    let kept = capture::submit(kept, context, "e79-life-cancel-a-kept-b");
    oracle::motion(&kept, 0.25, true);
    oracle::vertices(&renderer, context, 0.625, false);
    drop(held_cancelled);
    let observer = renderer.scene.test_skin_snapshot().unwrap();
    let sequence = renderer.scene.temporal_submitted_sequence();
    let mut empty = requests.clone();
    empty[0].rect.width = 0;
    let no_render = capture::encode(&mut renderer, context, &empty).unwrap();
    capture::submit(no_render, context, "e79-life-no-render");
    let retained = renderer.scene.test_skin_snapshot().unwrap();
    assert_eq!(observer.vertices(0).0, retained.vertices(0).0);
    assert_eq!(
        observer.vertices(0).1.allocation_identity(),
        retained.vertices(0).1.allocation_identity()
    );
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    drop(retained);
    // 单独取消后原恢复必须重新生成current，previous失效，后续才重建有效历史。
    let cancelled = capture::encode(&mut renderer, context, &requests).unwrap();
    let cancelled_owner = renderer.scene.test_skin_snapshot().unwrap();
    drop(cancelled);
    assert_eq!(renderer.scene.temporal_submitted_sequence(), sequence);
    let recovery = draw(&mut renderer, context, &requests, "e79-life-recovery");
    oracle::motion(&recovery, 0., false);
    drop(cancelled_owner);
    let steady = draw(&mut renderer, context, &requests, "e79-life-steady");
    oracle::motion(&steady, 0., true);
    // Fail prepare发生在真实唯一参与者，CPU派生不能把候选提前标成可复用。
    fixture::pose(&mut renderer, &assets, 6, [0.75, 0.], false);
    let failed = capture::encode(&mut renderer, context, &requests).unwrap();
    let failed_owner = renderer.scene.test_skin_snapshot().unwrap();
    let before = renderer.scene.temporal_submitted_sequence();
    renderer.scene.fail_next_temporal_prepare();
    assert!(matches!(
        context.submit_frame(failed.frame.finish()),
        Err(xor_gpu::GpuFrameSubmitError::Preparation(_))
    ));
    assert!(!failed_owner.ready());
    assert_eq!(renderer.scene.temporal_submitted_sequence(), before);
    drop(failed_owner);
    let _recover = draw(
        &mut renderer,
        context,
        &requests,
        "e79-life-failed-prepare-recovery",
    );
    budget_rejection(context, &scene, &assets, &requests);
    let mut gap = requests.clone();
    gap[0].auxiliary_outputs.motion_vectors = false;
    let _gap = draw(&mut renderer, context, &gap, "e79-life-motion-off-gap");
    assert_eq!(renderer.scene.temporal_submitted_sequence(), None);
    let resumed = draw(
        &mut renderer,
        context,
        &requests,
        "e79-life-motion-on-first",
    );
    oracle::motion(&resumed, 0., false);
    weak(&scene, &assets, &requests);
    drop(renderer);
    super::super::target_budget::support::wait(context.device());
    // 只有observer保留原S几何+previous+影响行；所有其他owner和Frame已退出。
    assert_eq!(geometry.used_bytes(), observer.geometry_bytes());
    assert_eq!(tables.used_bytes(), observer.table_bytes());
    assert_eq!(targets.used_bytes(), 0);
    assert_eq!(staging.load(std::sync::atomic::Ordering::Acquire), 0);
    drop(observer);
    assert_eq!(geometry.used_bytes(), 0);
    assert_eq!(tables.used_bytes(), 0);
}
fn draw(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    requests: &[RenderCanvasRequest],
    label: &str,
) -> capture::Capture {
    capture::submit(
        capture::encode(renderer, context, requests).unwrap(),
        context,
        label,
    )
}
fn budget_rejection(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    requests: &[RenderCanvasRequest],
) {
    let config = ProductionRendererConfig {
        scene_optional_pipeline_limit: 0,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    let budgets: [ResourceBudget; 3] = [
        renderer.scene.geometry_pages.budget().clone(),
        renderer.scene.instance_buffers.resource_budget().clone(),
        renderer.scene.target_budget.clone(),
    ];
    let before = budgets.each_ref().map(ResourceBudget::used_bytes);
    assert!(capture::encode(&mut renderer, context, requests).is_err());
    assert!(renderer.scene.test_skin_snapshot().is_none());
    assert_eq!(renderer.scene.temporal_submitted_sequence(), None);
    assert_eq!(budgets.each_ref().map(ResourceBudget::used_bytes), before);
}
fn weak(
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    requests: &[RenderCanvasRequest],
) {
    let context = super::super::shared_surface::fixture::context(true);
    let mut renderer = fixture::renderer(&context, scene, assets, SceneMsaaMode::Disabled, 0);
    let mut requests = requests.to_vec();
    requests[0].auxiliary_outputs.motion_vectors = false;
    assert!(capture::encode(&mut renderer, &context, &requests).is_err());
    assert!(renderer.scene.test_skin_snapshot().is_none());
    assert_eq!(renderer.scene.temporal_submitted_sequence(), None);
}
