//! immutable query/slab同版票据、取消恢复、NoRender与全live准入；不放宽少一字节门。
use super::*;
pub(super) fn verify(
    actual: &mut WgpuCanvasRenderer,
    baseline: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    views: &[RenderCanvasRequest],
) {
    let budget = actual.scene.occlusion.test_budget();
    let original = actual
        .scene
        .occlusion_consumer
        .test_retained_resources(0)
        .unwrap();
    let bg = actual
        .scene
        .occlusion_consumer
        .binding(0)
        .unwrap()
        .group
        .clone();
    let fee = budget.used_bytes();
    let mut no_render = views.to_vec();
    for r in &mut no_render {
        r.rect.x = 200;
    }
    f::draw(actual, context, &no_render);
    assert!(!actual.diagnostics().occlusion_producer.query_enabled);
    assert_eq!(actual.diagnostics().occlusion_producer.query_view_count, 0);
    assert!(actual.scene.occlusion_consumer.binding(0).is_none());
    assert_eq!(
        budget.used_bytes(),
        fee,
        "held observer期间NoRender不撤销cache计费"
    );
    let retained = actual
        .scene
        .occlusion_consumer
        .test_retained_resources(0)
        .unwrap();
    assert_eq!(original.0, retained.0);
    for (a, b) in original.1.iter().zip(&retained.1) {
        assert!(a.same_allocation(b));
    }
    drop(retained);
    let mut changed = views.to_vec();
    changed[0].view_camera.as_mut().unwrap().camera.position[0] += 0.125;
    let pending = f::encode(actual, context, &changed).unwrap();
    let canceled = actual
        .scene
        .occlusion_consumer
        .test_retained_resources(0)
        .unwrap();
    assert!(!original.1[0].same_allocation(&canceled.1[0]));
    drop(pending);
    assert!(actual.upload_pool.scene_recovery_pending());
    let restored = f::draw(actual, context, views);
    let reference = f::draw(baseline, context, views);
    f::equal("e85-cancel-restored-current-depth", &restored, &reference);
    assert_eq!(actual.diagnostics().occlusion_producer.query_view_count, 2);
    let current = actual
        .scene
        .occlusion_consumer
        .test_retained_resources(0)
        .unwrap();
    assert!(!canceled.1[0].same_allocation(&current.1[0]));
    drop(bg);
    drop(original);
    let before = budget.used_bytes();
    let exact = canceled
        .1
        .iter()
        .filter(|l| !current.1.iter().any(|c| c.same_allocation(l)))
        .map(|l| l.bytes())
        .sum::<u64>();
    drop(canceled);
    assert_eq!(
        budget.used_bytes(),
        before - exact,
        "原observer末owner按实际不同allocation精确退款"
    );
    drop(current);
}
pub(super) fn budget(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
) {
    let config = fixture::config(false, false, true);
    let mut warm = f::renderer(context, scene, assets, config, false);
    f::draw(&mut warm, context, views);
    let required = warm.scene.occlusion.test_budget().used_bytes();
    assert!(required > 1);
    let mut low = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            occlusion_producer_budget_bytes: required - 1,
            ..config
        },
        false,
    );
    let before = low.diagnostics().clone();
    assert!(f::encode(&mut low, context, views).is_err());
    assert_eq!(low.diagnostics(), &before);
    assert_eq!(low.scene.occlusion.test_budget().used_bytes(), 0);
    let mut pso = f::renderer(
        context,
        scene,
        assets,
        ProductionRendererConfig {
            gpu_multi_draw: false,
            scene_optional_pipeline_limit: 11,
            ..config
        },
        false,
    );
    let before = pso.diagnostics().clone();
    assert!(f::encode(&mut pso, context, views).is_err());
    assert_eq!(pso.diagnostics(), &before);
    assert!(pso.scene.occlusion_consumer.program.is_none());
    assert_eq!(pso.scene.occlusion.test_budget().used_bytes(), 0);
    let budget = warm.scene.occlusion.test_budget();
    let held = warm
        .scene
        .occlusion_consumer
        .test_retained_resources(0)
        .unwrap();
    let bg = warm
        .scene
        .occlusion_consumer
        .binding(0)
        .unwrap()
        .group
        .clone();
    drop(warm);
    assert_eq!(
        budget.used_bytes(),
        held.1.iter().map(|l| l.bytes()).sum::<u64>()
    );
    drop(bg);
    drop(held);
    assert_eq!(budget.used_bytes(), 0);
}
