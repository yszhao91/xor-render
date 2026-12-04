//! 空视口仍提交权威资产/Scene；后续真实视口不得沿旧catalog或继承空帧reader。
use super::*;

#[test]
#[ignore = "真实GPU：公开NoRender更新权威资产/20实例，next actual与fresh一致，空host不保producer票据"]
fn no_render_commits_authority_then_actual_frame_uses_future_catalog() {
    let (device, queue) = device(false);
    let limits = device.limits();
    let old_assets = texture_uploads::assets([180, 30, 20, 255], 1, [4, 4]);
    let next_assets = texture_uploads::assets([30, 20, 180, 255], 2, [4, 4]);
    let old_scene = texture_uploads::scene();
    let next_scene = support::expanded(&old_scene, 20);
    let view_bytes = support::view_bytes(64, &limits);
    let old_catalog = support::catalog_bytes(1, &limits);
    let new_catalog = support::catalog_bytes(20, &limits);
    let config = support::config(view_bytes + old_catalog + new_catalog);
    let mut renderer = support::configured(&device, &old_scene, &old_assets, config);
    let prior = frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    resident_texture::support::settle(&mut renderer, &device);
    let account = renderer.scene.occlusion.test_budget();
    let old_texture = resident_texture::support::owner(&renderer, "paint");
    let old_revision = renderer.scene.occlusion_mesh_revision;
    renderer.set_assets(&next_assets);
    renderer.set_scene(&next_scene);
    let empty =
        frame::encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    assert!(empty.hdr.is_none());
    assert_eq!(renderer.scene.mesh.instances.len(), 20);
    assert!(!renderer.assets_dirty && !renderer.scene_dirty);
    assert!(renderer.pending_instances.is_empty());
    assert!(renderer.scene.occlusion_mesh_revision > old_revision);
    assert!(!renderer.scene.occlusion.has_render_work());
    let diag = &renderer.diagnostics().occlusion_producer;
    assert!(!diag.recorded && diag.view_count == 0 && diag.seed_candidates == 0);
    assert_eq!(
        account.used_bytes(),
        view_bytes + old_catalog,
        "NoWork只保原缓存，不提前分配新catalog"
    );
    assert_eq!(diag.current_capacity_bytes, account.used_bytes());
    let current_texture = resident_texture::support::owner(&renderer, "paint");
    assert_ne!(current_texture.0, old_texture.0);
    queue.submit([empty.encoder.finish()]);
    frame::wait(&device);
    let raw = resident_texture::raw::mip(&current_texture, 0, &device, &queue);
    image::save("joint-no-render-new-asset", "rgba", &raw);
    assert_eq!(raw.as_slice(), &*next_assets.textures[0].mips[0].rgba8);
    drop(old_texture);
    drop(current_texture);
    resident_texture::support::settle(&mut renderer, &device);

    // 已完成上传之后再保持一条真实空host命令，不能用采样probe替换该NoRender。
    let held_empty =
        frame::encode_requests(&mut renderer, &device, &queue, [64, 64], [64, 64], &[]).unwrap();
    let actual = frame::encode(&mut renderer, &device, &queue, [64, 64])
        .unwrap()
        .submit(&device, &queue);
    let expected = support::fresh(&device, &queue, &next_scene, &next_assets, config, [64, 64]);
    frame::compare("joint-no-render-next-actual", &actual, &expected);
    assert_ne!(
        actual.hdr, prior.hdr,
        "同尺寸真实FS必须显示新权威资产/Scene"
    );
    resident_texture::support::settle(&mut renderer, &device);
    assert!(renderer.diagnostics().occlusion_producer.recorded);
    assert_eq!(renderer.scene.occlusion.stats().seed_candidates, 20);
    assert_eq!(account.used_bytes(), view_bytes + new_catalog);
    drop(renderer);
    assert_eq!(
        account.used_bytes(),
        0,
        "无采样host不得留存旧producer read tickets"
    );
    drop(held_empty);
    assert_eq!(account.used_bytes(), 0);
}
