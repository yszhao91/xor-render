//! 默认Full策略下的普通作者修订；真实纹理替换不重建几何/对象/LOD/Count。
use super::{fixture as f, owners::*, *};

#[test]
#[ignore = "实际GPU：普通纹理窄COW/混合Delta/旧Pending/NoRender/全取消/原quota"]
fn ordinary_texture_revisions_keep_scene_directories_and_transaction_lifetimes() {
    let ctx = io::context(false);
    let (mut scene, mut assets) = data::input();
    let mut actual = f::renderer(&ctx, &scene, &assets, f::config());
    let before = f::draw(&mut actual, &ctx);
    io::save("e70-before", &actual, &before);
    f::settle(&mut actual, &ctx);
    let accounts = Ledgers::new(&actual);
    let budget = actual.scene.resident_texture_budget.clone();
    let directories = Directories::new(&actual);
    let old = TextureReaders::new(&actual);
    let root = actual.scene.bounds.root();
    let records = actual
        .scene
        .bounds
        .world_records()
        .map(|(n, id, b)| (n, id.to_owned(), b))
        .collect::<Vec<_>>();
    let held = f::encode(&mut actual, &ctx, true).unwrap();
    let cpu_vertices = actual.scene.mesh.vertices.as_ptr();
    let cpu_bins = actual.scene.mesh.base_bins.as_ptr();
    let cpu_lod = actual.scene.mesh.lod.bins.as_ptr();
    assets.textures[0] = data::texture(2, [30, 220, 70, 255]);
    assert!(actual.set_assets(&assets));
    assert!(!actual.assets_dirty && actual.texture_residency_dirty);
    let next = f::encode(&mut actual, &ctx, true).unwrap();
    f::no_geometry_upload(&actual, true);
    directories.same(&actual, true);
    assert_eq!(cpu_vertices, actual.scene.mesh.vertices.as_ptr());
    assert_eq!(cpu_bins, actual.scene.mesh.base_bins.as_ptr());
    assert_eq!(cpu_lod, actual.scene.mesh.lod.bins.as_ptr());
    assert_eq!(root, actual.scene.bounds.root());
    assert_eq!(
        records,
        actual
            .scene
            .bounds
            .world_records()
            .map(|(n, id, b)| (n, id.to_owned(), b))
            .collect::<Vec<_>>()
    );
    old.different(&actual);
    let native_count = ctx.indexed_indirect_count_support().max_count().is_some();
    assert_eq!(
        actual.scene.lod.as_ref().unwrap().draw_count().is_some(),
        native_count
    );
    assert_eq!(
        actual
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls
            > 0,
        native_count
    );
    // 保持同renderer命令编码顺序，不能让新版本先写后提交旧主图。
    io::equal("e70-old-held-command", &held.submit(&ctx), &before);
    let changed = next.submit(&ctx);
    assert_ne!(before.hdr, changed.hdr, "真实作者修订必须改变主图采样");
    f::reference(
        &actual,
        &ctx,
        &scene,
        &assets,
        &changed,
        "e70-ordinary-v2-fresh",
    );
    let cache = actual.scene.materials.as_ref().unwrap();
    let (texture, lease) = cache.test_asset_texture_with_resource("revision-image");
    let mip = &assets.textures[0].mips[0];
    assert_eq!(
        super::super::target_budget::support::read(&texture, 4, ctx.device(), ctx.queue())
            .as_slice(),
        mip.rgba8.as_ref()
    );
    assert_eq!(texture.mip_level_count(), 3);
    assert_eq!(lease.bytes(), 84);
    drop((texture, lease));
    f::settle(&mut actual, &ctx);
    let current = cache_capacity(&actual);
    assert!(budget.used_bytes() > current, "旧BG/Texture配对票据仍收费");
    drop(old);
    assert_eq!(
        budget.used_bytes(),
        current,
        "最后旧owner退出才退旧纹理费用"
    );
    accounts.save("e70-ordinary-v2-ledgers");
    lifecycle::verify(&mut actual, &ctx, &mut scene, &mut assets);
    drop((directories, actual));
    super::super::target_budget::support::wait(ctx.device());
    accounts.zero();
    accounts.save("e70-final-ledgers");
    budget::verify(&ctx, &scene, &assets);
}
pub(super) fn cache_capacity(renderer: &WgpuCanvasRenderer) -> u64 {
    renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .resident_stats()
        .current_capacity_bytes
}
