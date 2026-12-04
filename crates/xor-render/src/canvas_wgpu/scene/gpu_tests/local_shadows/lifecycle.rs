//! 一次COW/NoRender/真正取消/低额度；旧paid texture身份与最后票据退款。
use super::*;
pub(super) fn check(
    ctx: &Arc<GpuContext>,
    mut actual: WgpuCanvasRenderer,
    source: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    attributes: bool,
) {
    f::settle(&mut actual, ctx);
    let budget = actual.scene.target_budget.clone();
    let visibility = actual.scene.visibility_budget.clone();
    let old = actual.scene.local_shadows.lighting_snapshot().unwrap();
    let leases = old.test_all_leases();
    let old_bytes: u64 = leases.iter().map(ResourceLease::bytes).sum();
    let held = f::encode(
        &mut actual,
        ctx,
        &[super::super::target_budget::support::request(f::EXTENT)],
    )
    .unwrap();
    let mut changed = source.clone();
    for l in &mut changed.lights {
        l.local_shadow.resolution = 256;
    }
    actual.set_scene(&changed);
    let empty = f::encode(&mut actual, ctx, &[]).unwrap();
    assert!(actual.scene.local_shadows.lighting_snapshot().is_none());
    assert_eq!(actual.upload_pool.test_last_read_resource_count(), 0);
    empty.submit(ctx);
    assert!(budget.used_bytes() >= old_bytes);
    let fresh = f::draw(&mut actual, ctx);
    let now = actual.scene.local_shadows.lighting_snapshot().unwrap();
    assert!(!old.same_resources(&now));
    assert_ne!(old.test_texture(), now.test_texture());
    let mut reference = f::renderer(ctx, &changed, assets, attributes, 128 * 1024 * 1024);
    assert_eq!(fresh.hdr, f::draw(&mut reference, ctx).hdr);
    drop(reference);
    // 同R=256的有效旧array保持paid；恢复原source R128需要新同版资源。
    actual.set_scene(source);
    let canceled = f::encode(
        &mut actual,
        ctx,
        &[super::super::target_budget::support::request(f::EXTENT)],
    )
    .unwrap();
    drop(canceled);
    let recovered = f::draw(&mut actual, ctx);
    let mut reference = f::renderer(ctx, source, assets, attributes, 128 * 1024 * 1024);
    assert_eq!(recovered.hdr, f::draw(&mut reference, ctx).hdr);
    drop(reference);
    let mut rejected = f::renderer(ctx, source, assets, attributes, old_bytes - 1);
    let dirty = (rejected.scene_dirty, rejected.lighting_dirty);
    let before = rejected.scene.target_budget.used_bytes();
    assert!(matches!(
        f::encode(
            &mut rejected,
            ctx,
            &[super::super::target_budget::support::request(f::EXTENT)]
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "局部阴影array/lookup/raster全部活owner",
            ..
        })
    ));
    assert_eq!((rejected.scene_dirty, rejected.lighting_dirty), dirty);
    assert_eq!(rejected.scene.target_budget.used_bytes(), before);
    assert!(rejected.scene.local_shadows.lighting_snapshot().is_none());
    drop(rejected);
    drop(held);
    drop(leases);
    drop(old);
    drop(now);
    f::settle(&mut actual, ctx);
    drop(actual);
    assert_eq!(budget.used_bytes(), 0, "最后原target所有owner结束才退款");
    assert_eq!(visibility.used_bytes(), 0);
}
