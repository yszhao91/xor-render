//! 完整取消恢复必须用空基线计划的未来容量，producer沿同一账本保留旧真正owner。
use super::*;

#[test]
#[ignore = "真实GPU：公开全取消恢复20实例，空基线future容量/新scope/同producer账本及fresh图像"]
fn cancelled_public_frame_recovers_with_admitted_future_storage_capacities() {
    let (device, queue) = device(false);
    let limits = device.limits();
    let old_assets = texture_uploads::assets([180, 30, 20, 255], 1, [4, 4]);
    let next_assets = texture_uploads::assets([30, 20, 180, 255], 2, [4, 4]);
    let old_scene = texture_uploads::scene();
    let next_scene = support::expanded(&old_scene, 20);
    let view_bytes = support::view_bytes(64, &limits);
    let catalog_bytes = support::catalog_bytes(20, &limits);
    // 两个完整20条目录同时收费；Recovery不能reset为另一个免费预算实例。
    let config = support::config(view_bytes + 2 * catalog_bytes);
    let mut renderer = support::configured(&device, &old_scene, &old_assets, config);
    let prior = frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    resident_texture::support::settle(&mut renderer, &device);
    let account = renderer.scene.occlusion.test_budget();
    renderer.set_assets(&next_assets);
    renderer.set_scene(&next_scene);
    let cancelled = frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    let cancelled_buffers = state::object_buffers(&renderer);
    let cancelled_texture = resident_texture::support::owner(&renderer, "paint");
    let old_catalog = renderer.scene.occlusion.test_catalog_buffers().unwrap();
    assert_eq!(account.used_bytes(), view_bytes + catalog_bytes);
    drop(cancelled);
    {
        let pending = renderer.upload_pool.begin(&device).unwrap();
        assert!(
            pending.scene_rebuild_required,
            "必须是实际all-cancel路径，不可模拟恢复标记"
        );
    }
    let recovered = frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
    assert_eq!(account.used_bytes(), view_bytes + 2 * catalog_bytes);
    assert_eq!(
        renderer.scene.occlusion.test_budget().used_bytes(),
        account.used_bytes()
    );
    let new_catalog = renderer.scene.occlusion.test_catalog_buffers().unwrap();
    for ((old_buffer, old_lease), (new_buffer, new_lease)) in old_catalog.iter().zip(&new_catalog) {
        assert_ne!(old_buffer, new_buffer);
        assert!(!old_lease.same_allocation(new_lease));
    }
    assert_eq!(renderer.scene.mesh.instances.len(), 20);
    assert!(renderer.scene.instance_buffers.storage_buffers().unwrap()[2].size() >= 20 * 16);
    for (old, new) in cancelled_buffers
        .iter()
        .zip(state::object_buffers(&renderer))
    {
        assert_ne!(*old, new, "Recovery不能借取消前未提交的新GPU缓冲");
    }
    let current_texture = resident_texture::support::owner(&renderer, "paint");
    assert_ne!(current_texture.0, cancelled_texture.0);
    drop(new_catalog);
    drop(current_texture);
    let actual = recovered.submit(&device, &queue);
    let expected = support::fresh(&device, &queue, &next_scene, &next_assets, config, [64, 64]);
    frame::compare("joint-authoritative-recovery-future", &actual, &expected);
    assert_ne!(actual.hdr, prior.hdr, "恢复的真实FS必须消费新资产和20实例");
    let references = support::read_buffer(
        renderer.scene.instance_buffers.storage_buffers().unwrap()[2],
        &device,
        &queue,
    );
    image::save(
        "joint-authoritative-recovery-references",
        "bin",
        &references,
    );
    let rows = references[..20 * 16].as_chunks::<16>().0;
    let scope = u32::from_le_bytes(rows[0][8..12].try_into().unwrap());
    assert_ne!(scope, 0, "实际GPU绘制引用必须完成最后scope stamp");
    for row in rows {
        assert_eq!(u32::from_le_bytes(row[8..12].try_into().unwrap()), scope);
        assert_ne!(u32::from_le_bytes(row[4..8].try_into().unwrap()), 0);
    }
    resident_texture::support::settle(&mut renderer, &device);
    assert_eq!(
        account.used_bytes(),
        view_bytes + 2 * catalog_bytes,
        "paired旧observer仍是真正最后owner"
    );
    drop(old_catalog);
    assert_eq!(account.used_bytes(), view_bytes + catalog_bytes);
    drop(cancelled_buffers);
    drop(cancelled_texture);
    assert!(!renderer.scene.instance_buffers.scope_reset_pending());
    assert!(
        !renderer.assets_dirty && !renderer.scene_dirty && renderer.pending_instances.is_empty()
    );
    assert!(renderer.diagnostics().occlusion_producer.recorded);
    drop(renderer);
    assert_eq!(account.used_bytes(), 0);
}
