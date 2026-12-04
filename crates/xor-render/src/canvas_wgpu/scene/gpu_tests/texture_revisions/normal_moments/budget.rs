//! 现有owner不能预退款；低额度拒绝后作者回退只解除dirty，不抬原limit。
use super::*;
pub(super) fn verify(
    ctx: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let config = ProductionRendererConfig {
        resident_texture_budget_bytes: 384,
        ..fixture::config()
    };
    let mut actual = fixture::renderer(ctx, scene, assets, config);
    let baseline = f::draw(&mut actual, ctx);
    f::settle(&mut actual, ctx);
    let accounts = Ledgers::new(&actual);
    let directories = Directories::new(&actual);
    let used = accounts.used();
    let quota = actual.scene.resident_texture_budget.clone();
    assert_eq!((quota.used_bytes(), quota.limit_bytes()), (384, 384));
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    let mut next = assets.clone();
    fixture::replace(&mut next, assets.textures[0].revision + 1);
    actual.set_assets(&next);
    assert!(matches!(
        f::encode(&mut actual, ctx, true),
        Err(
            crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 100,
                reserved_bytes: 384,
                max_bytes: 384,
                ..
            }
        )
    ));
    assert_eq!(accounts.used(), used);
    assert_eq!(quota.limit_bytes(), 384);
    assert!(actual.texture_residency_dirty);
    directories.same(&actual, true);
    let now = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_normal_moment_planes(Some("revision-image"))
        .unwrap();
    for (a, b) in old.iter().zip(&now) {
        assert_eq!(a.0, b.0);
        assert!(a.1.same_allocation(&b.1));
    }
    drop(now);
    actual.set_assets(assets);
    io::equal(
        "e72-budget-author-retry",
        &f::draw(&mut actual, ctx),
        &baseline,
    );
    drop((old, directories, actual));
    super::super::super::target_budget::support::wait(ctx.device());
    accounts.zero();
}
