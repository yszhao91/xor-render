//! 实际生产入口和实际owner观察；低额度拒绝前后不替换内部GPU资源。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn resources(r: &WgpuCanvasRenderer) -> Vec<(wgpu::Buffer, ResourceLease)> {
    let resources = r.scene.shadow_casters.as_ref().unwrap().test_resources();
    assert_eq!(resources.len(), 7);
    for (buffer, lease) in &resources {
        assert_eq!(buffer.size(), lease.bytes());
    }
    resources
}

pub(super) fn settle(r: &mut WgpuCanvasRenderer, ctx: &Arc<GpuContext>) {
    drop(r.upload_pool.begin(ctx.device()).unwrap());
}

pub(super) fn encode(
    r: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    views: &[RenderCanvasRequest],
    hdr: bool,
) -> Result<super::super::super::scene_msaa::fixture::Pending, CanvasRenderError> {
    super::super::super::scene_msaa::fixture::encode(r, ctx, f::EXTENT, views, 1, true, hdr)
}

pub(super) fn reject_before_commit(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
    mut cfg: ProductionRendererConfig,
    limit: u64,
) {
    let seed = u64::from(ctx.device().limits().min_uniform_buffer_offset_alignment).max(256) * 16;
    let mut tiny = cfg;
    tiny.visibility_budget_bytes = seed - 1;
    assert!(
        matches!(WgpuCanvasRenderer::try_with_context(ctx, FORMAT, 1, tiny),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource:"GPU可见性缓冲",requested_bytes,reserved_bytes:0,max_bytes
        }) if requested_bytes == seed && max_bytes == seed - 1)
    );
    cfg.visibility_budget_bytes = limit;
    let mut rejected = f::renderer(ctx, scene, assets, cfg);
    let budget = rejected.scene.visibility_budget.clone();
    let initial = budget.used_bytes();
    let mesh = rejected.scene.mesh.instances.clone();
    let diagnostics = rejected.diagnostics().clone();
    let dirty = (
        rejected.scene_dirty,
        rejected.assets_dirty,
        rejected.lighting_dirty,
    );
    let pending = rejected.upload_pool.test_pending_transfer_count();
    assert!(matches!(encode(&mut rejected, ctx, views, false),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource:"独立阴影caster/共享可见性缓冲", max_bytes, ..
        }) if max_bytes == limit));
    assert_eq!(rejected.scene.mesh.instances, mesh);
    assert_eq!(rejected.diagnostics(), &diagnostics);
    assert_eq!(
        (
            rejected.scene_dirty,
            rejected.assets_dirty,
            rejected.lighting_dirty
        ),
        dirty
    );
    assert_eq!(rejected.upload_pool.test_pending_transfer_count(), pending);
    assert!(rejected.scene.shadow_casters.is_none());
    assert!(rejected.scene.visibility.as_ref().unwrap().scene.is_none());
    assert_eq!(budget.used_bytes(), initial, "所有纯准入票据在拒绝后释放");
    f::json(
        "e57-life-budget-reject",
        serde_json::json!({
            "limit":limit,"seed_bytes":initial,"after_reject":budget.used_bytes(),
            "scene_identity_copy_unchanged":true
        }),
    );
    drop(rejected);
    assert_eq!(budget.used_bytes(), 0);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compare_fresh(
    ctx: &Arc<GpuContext>,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    views: &[RenderCanvasRequest],
    cfg: ProductionRendererConfig,
    actual: &WgpuCanvasRenderer,
    capture: &f::Capture,
    label: &str,
) {
    let mut fresh = f::renderer(ctx, source, assets, cfg);
    let expected = f::draw(&mut fresh, ctx, views);
    f::equal(label, capture, &expected);
    for slot in 0..2 {
        assert_eq!(
            super::super::observation::depth(
                actual,
                ctx,
                slot,
                &format!("{label}-actual-{slot}"),
                true
            ),
            super::super::observation::depth(
                &fresh,
                ctx,
                slot,
                &format!("{label}-fresh-{slot}"),
                true
            )
        );
    }
}
