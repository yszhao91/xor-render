//! 新派生优化不足额度回原refit/GPU根遍历，不提高原hardlimit。
use super::*;
pub(super) fn verify(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
) {
    let mut baseline = f::renderer(context, scene, assets, fixture::config(false), false);
    let reference = f::draw(&mut baseline, context, views);
    let required = baseline.scene.visibility_budget.used_bytes();
    let config = ProductionRendererConfig {
        visibility_budget_bytes: required,
        ..fixture::config(true)
    };
    let mut low = f::renderer(context, scene, assets, config, false);
    let ai = f::draw(&mut low, context, views);
    f::equal("e89-original-hard-limit-cold", &ai, &reference);
    let original = low.scene.test_spatial_tree_owner().unwrap();
    let ai = f::draw(&mut low, context, views);
    f::equal("e89-coarse-budget-fail-open", &ai, &reference);
    assert!(low.diagnostics().spatial.maintenance_budget_deferred);
    assert!(low.scene.test_spatial_frame_owner().is_none());
    assert!(!low.scene.graph.spatial_coarse_layout().enabled());
    assert_eq!(low.diagnostics().spatial.coarse_frame_copy_bytes, 0);
    assert_eq!(low.scene.visibility_budget.used_bytes(), required);
    for r in [&mut low, &mut baseline] {
        fixture::move_source(r, "bulk-0", [0.75, 0.5, 0.75]);
    }
    f::draw(&mut low, context, views);
    let ai = f::draw(&mut low, context, views);
    let bi = f::draw(&mut baseline, context, views);
    f::equal("e89-build-budget-fail-open", &ai, &bi);
    assert!(low.diagnostics().spatial.maintenance_budget_deferred);
    assert_eq!(low.diagnostics().spatial.maintenance_work_items, 0);
    assert!(!low.diagnostics().spatial.maintenance_pending);
    assert!(original
        .1
        .same_allocation(&low.scene.test_spatial_tree_owner().unwrap().1));
    let budget = low.scene.visibility_budget.clone();
    drop(low);
    assert_eq!(budget.used_bytes(), original.1.bytes());
    drop(original);
    assert_eq!(budget.used_bytes(), 0);
}
