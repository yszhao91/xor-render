//! 原288B额度不预支旧owner退款；只替换作者尾时拒绝20B，保留旧主图与dirty。
use super::*;
pub(super) fn verify(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let config = ProductionRendererConfig {
        resident_texture_budget_bytes: 288,
        ..fixture::config()
    };
    let mut actual = fixture::renderer(ctx, scene, assets, config);
    let baseline = f::draw(&mut actual, ctx);
    f::settle(&mut actual, ctx);
    let accounts = Ledgers::new(&actual);
    let environment_budget = actual.scene.environment.test_budget();
    let directories = Directories::new(&actual);
    let used = (accounts.used(), environment_budget.used_bytes());
    let quota = actual.scene.resident_texture_budget.clone();
    assert_eq!((quota.used_bytes(), quota.limit_bytes()), (288, 288));
    let old = TextureReaders::new(&actual);
    let mut next = assets.clone();
    fixture::replace(&mut next, assets.textures[0].revision + 1);
    actual.set_assets(&next);
    assert!(matches!(
        f::encode(&mut actual, ctx, true),
        Err(
            crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 20,
                reserved_bytes: 288,
                max_bytes: 288,
                ..
            }
        )
    ));
    assert_eq!((accounts.used(), environment_budget.used_bytes()), used);
    assert_eq!(quota.limit_bytes(), 288);
    assert!(actual.texture_residency_dirty);
    directories.same(&actual, true);
    old.same(&actual);
    actual.set_assets(assets);
    io::equal(
        "e73-budget-author-retry",
        &f::draw(&mut actual, ctx),
        &baseline,
    );
    drop((old, directories, actual));
    super::super::super::target_budget::support::wait(ctx.device());
    accounts.zero();
    assert_eq!(environment_budget.used_bytes(), 0);
}
