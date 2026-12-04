//! 实机Charlie派生与源/COW/取消合同；主材质分层画质由独立B合同验证。
use super::*;
#[path = "sheen_environment/capture.rs"]
pub(in crate::canvas_wgpu::scene::gpu_tests) mod capture;
#[path = "sheen_environment/fixture.rs"]
mod fixture;
#[path = "sheen_environment/lifecycle.rs"]
mod lifecycle;
#[path = "sheen_environment/oracle.rs"]
mod oracle;

#[test]
#[ignore = "真实GPU：Ready HDR→Charlie全部mips/E、Bounded额度、取消COW和同账本退款"]
fn e80_sheen_environment_charlie_energy_and_version_leases_are_real() {
    let (device, queue) = device(false);
    let (mut renderer, mut scene, mut assets) = fixture::renderer(&device);
    let budget = renderer.scene.environment.test_budget();
    // 构造/无需求/未Ready源不偷建派生程序或新Texture。
    assert_eq!(
        renderer.scene.environment.sheen_prepared_pipeline_count(),
        0
    );
    let first = fixture::plan(&mut renderer, &device, &assets, &scene, false);
    assert_eq!(first.new_capacity_bytes(), 0);
    assert!(!first.cook_required());
    drop(first);
    fixture::ready_source(
        &mut renderer,
        &device,
        &queue,
        &assets.environments[0],
        "e80-sheen-source-a",
    );
    let before = renderer.scene.environment.test_outputs().unwrap();
    let source_raw = capture::cube(
        &before.source_cube.as_ref().unwrap().texture,
        &device,
        &queue,
    );
    image::save("e80-charlie-source-a-all-mips", "rgba16f", &source_raw);
    oracle::constant_source(
        &source_raw,
        before.source_cube_size,
        before.source_mip_count,
        [0.25, 0.5, 1.0],
    );
    let prefilter = capture::texture(&before.prefilter.texture, 0, &device, &queue);
    let source = before.source_cube.as_ref().unwrap().lease.clone();
    drop(before);
    lifecycle::cold_and_cancel(&mut renderer, &device, &queue, &assets, &scene);
    let old = renderer.scene.environment.sheen_binding_snapshot().unwrap();
    assert!(old.ready);
    let raw = capture::cube(&old.cube.texture, &device, &queue);
    let energy = capture::texture(&old.energy.texture, 0, &device, &queue);
    image::save("e80-charlie-a-all-mips", "rgba16f", &raw);
    image::save("e80-charlie-e", "rgba16f", &energy);
    oracle::constant_cube(&raw, [0.25, 0.5, 1.0]);
    oracle::energy(&energy);
    // 派生链不得修改原GGX或原source实际owner。
    let after = renderer.scene.environment.test_outputs().unwrap();
    assert!(source.same_allocation(&after.source_cube.as_ref().unwrap().lease));
    assert_eq!(
        prefilter,
        capture::texture(&after.prefilter.texture, 0, &device, &queue)
    );
    drop(after);
    drop(source);
    lifecycle::replace_source(
        &mut renderer,
        &device,
        &queue,
        &mut assets,
        &mut scene,
        &old,
    );
    let current = renderer.scene.environment.sheen_binding_snapshot().unwrap();
    let next = capture::cube(&current.cube.texture, &device, &queue);
    image::save("e80-charlie-b-all-mips", "rgba16f", &next);
    oracle::constant_cube(&next, [0.5, 0.25, 0.125]);
    assert_ne!(raw, next);
    assert!(old.energy.lease.same_allocation(&current.energy.lease));
    drop(current);
    let mut held = device.create_command_encoder(&Default::default());
    let held_read = capture::encode_cube(&old.cube.texture, &mut held, &device);
    {
        let mut uploads = renderer.upload_pool.begin(&device).unwrap();
        old.retain_resources(&mut uploads);
        uploads.finish(&mut held);
    }
    let held_fee = old.cube.lease.bytes() + old.energy.lease.bytes();
    drop(old);
    drop(renderer);
    assert!(
        budget.used_bytes() >= held_fee,
        "真实尚未提交旧命令仍必须收费"
    );
    queue.submit([held.finish()]);
    let held_raw = capture::mapped(held_read, &device);
    image::save("e80-charlie-renderer-dropped-command", "rgba16f", &held_raw);
    assert_eq!(held_raw, raw);
    // 最后真实命令完成；账本0不意味着驱动VRAM瞬间释放。
    assert_eq!(budget.used_bytes(), 0);
}
