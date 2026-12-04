//! 只借真实生产owner观察额度/完整RGBA-HDR及各级深度；不换生产资源。
use super::*;
use crate::{
    canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError},
    production::RenderAssetSnapshot,
};
pub(super) fn settle(r: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    drop(r.upload_pool.begin(ctx.device()).unwrap());
}
pub(super) fn casters(r: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    let owners = r.scene.shadow_casters.as_ref().unwrap().test_resources();
    assert_eq!(owners.len(), 7);
    for (buffer, lease) in &owners {
        assert_eq!(buffer.size(), lease.bytes());
    }
    owners
}
pub(super) fn array_owner(r: &WgpuCanvasRenderer) -> (wgpu::Texture, ResourceLease) {
    let family = r.scene.shadow_families.family_for_view(0);
    (family.view.texture().clone(), family.lease.clone())
}
#[allow(clippy::too_many_arguments)]
pub(super) fn reject(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
    mut config: ProductionRendererConfig,
    limit: u64,
    target: bool,
) {
    if target {
        config.target_budget_bytes = limit;
    } else {
        config.visibility_budget_bytes = limit;
    }
    let mut r = f::renderer(ctx, source, assets, config);
    let budgets = (
        r.scene.target_budget.clone(),
        r.scene.visibility_budget.clone(),
    );
    let charges = (budgets.0.used_bytes(), budgets.1.used_bytes());
    let before = r.scene.mesh.instances.clone();
    let diagnostics = r.diagnostics().clone();
    let dirty = (r.scene_dirty, r.assets_dirty, r.lighting_dirty);
    let pending = r.upload_pool.test_pending_transfer_count();
    assert!(
        matches!(f::encode(&mut r, ctx, views), Err(CanvasRenderError::GpuResourceBudgetExceeded { max_bytes, .. }) if max_bytes == limit)
    );
    assert_eq!(before, r.scene.mesh.instances);
    assert_eq!(&diagnostics, r.diagnostics());
    assert_eq!(dirty, (r.scene_dirty, r.assets_dirty, r.lighting_dirty));
    assert_eq!(pending, r.upload_pool.test_pending_transfer_count());
    assert_eq!(charges, (budgets.0.used_bytes(), budgets.1.used_bytes()));
    assert!(r.scene.shadow_casters.is_none());
    assert_eq!(r.scene.shadow_families.resource_count(), 0);
    f::json(
        if target {
            "e58-life-target-reject"
        } else {
            "e58-life-visibility-reject"
        },
        serde_json::json!({"limit":limit,"seed_target":charges.0,"seed_visibility":charges.1,"after_target":budgets.0.used_bytes(),"after_visibility":budgets.1.used_bytes(),"diagnostics_and_dirty_unchanged":true,"pending_transfers":pending}),
    );
    drop(r);
    assert_eq!((budgets.0.used_bytes(), budgets.1.used_bytes()), (0, 0));
}
#[allow(clippy::too_many_arguments)]
pub(super) fn fresh(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
    config: ProductionRendererConfig,
    actual: &WgpuCanvasRenderer,
    capture: &f::Capture,
    label: &str,
) {
    let mut reference = f::renderer(ctx, source, assets, config);
    let expected = f::draw(&mut reference, ctx, views);
    f::equal(label, capture, &expected);
    f::save(&format!("{label}-actual-recorded"), actual, capture);
    f::save(&format!("{label}-fresh-recorded"), &reference, &expected);
    for family_slot in 0..views.len() as u32 {
        for cascade_index in 0..config.shadow_cascade_count() {
            let key = ShadowSliceKey {
                family_slot,
                cascade_index,
            };
            assert_eq!(
                observation::depth(
                    actual,
                    ctx,
                    key,
                    &format!("{label}-actual-{family_slot}-{cascade_index}"),
                    false
                ),
                observation::depth(
                    &reference,
                    ctx,
                    key,
                    &format!("{label}-fresh-{family_slot}-{cascade_index}"),
                    false
                )
            );
        }
    }
}
