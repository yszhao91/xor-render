//! 全取消恢复一次准入全部灯资源；独立旧命令占用峰值时保持缓存并允许重试。
use super::{super::*, support::*};
use crate::canvas_wgpu::{
    scene::light_tables::LightTable, uploads::FrameUploadPool, CanvasRenderError,
};

#[test]
#[ignore = "真实GPU：全取消恢复4352B整体准入差1B拒绝，旧读者释放后重试HDR正确"]
fn cancelled_frame_recovery_preserves_state_when_seed_reservation_is_rejected() {
    let (device, queue) = device(false);
    // 旧当前4288B + 空基线完整恢复4352B = 8640B；额外实际64B资源使峰值8704B。
    const LIMIT: u64 = 8703;
    let (mut scene, assets) = fixture(33);
    let mut renderer = renderer(&device, &scene, &assets, LIMIT);
    encode(&mut renderer, &device, &queue)
        .unwrap()
        .submit(&device, &queue);
    drop(renderer.upload_pool.begin(&device).unwrap());
    assert_eq!(renderer.scene.local_lighting.budget.used_bytes(), 4288);

    // 模拟另一宿主仍拥有64B旧灯表的编码读者；同一budget不会因为全取消而清零。
    let mut reserved = renderer.scene.local_lighting.budget.reserve(64).unwrap();
    let old_table = LightTable::new(&device, reserved.lease(64).unwrap());
    drop(reserved);
    let mut old_pool = FrameUploadPool::new(&device, 65536, 8);
    let mut old_reader = device.create_command_encoder(&Default::default());
    old_reader.clear_buffer(&old_table.buffer, 0, None);
    let mut old_frame = old_pool.begin(&device).unwrap();
    old_frame.retain_resource(old_table.lease.clone());
    old_frame.finish(&mut old_reader);
    drop(old_frame);
    drop(old_table);

    scene.lights[32].color = [0.1, 0.9, 0.2];
    renderer.set_scene(&scene);
    let cancelled = encode(&mut renderer, &device, &queue).unwrap();
    drop(cancelled);
    let before = cache(&renderer);
    let mesh = renderer.scene.mesh.instances.clone();
    let dirty = (
        renderer.scene_dirty,
        renderer.assets_dirty,
        renderer.lighting_dirty,
    );
    for _ in 0..2 {
        assert!(matches!(
            encode(&mut renderer, &device, &queue),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 4352,
                reserved_bytes: 4352,
                max_bytes: LIMIT,
                ..
            })
        ));
        assert_eq!(cache(&renderer), before);
        assert_eq!(renderer.scene.mesh.instances, mesh);
    }
    assert_eq!(
        (
            renderer.scene_dirty,
            renderer.assets_dirty,
            renderer.lighting_dirty
        ),
        dirty
    );
    assert!(
        renderer
            .upload_pool
            .begin(&device)
            .unwrap()
            .scene_rebuild_required,
        "恢复请求不依赖dirty标志，失败后必须持续等待重试"
    );

    drop(old_reader);
    drop(old_pool.begin(&device).unwrap());
    assert_eq!(renderer.scene.local_lighting.budget.used_bytes(), 4288);
    let restored = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(restored.lighting.uploaded_light_bytes, 33 * 64);
    assert!(restored.lighting.tracked_live_capacity_bytes <= LIMIT);
    let actual = restored.submit(&device, &queue);
    let mut reference = super::support::renderer(&device, &scene, &assets, LIMIT);
    let expected = encode(&mut reference, &device, &queue)
        .unwrap()
        .submit(&device, &queue);
    compare("budget-cancel-recovered-33", &actual, &expected);
    let stable = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(stable.lighting.uploaded_light_bytes, 0);
    compare(
        "budget-cancel-recovered-stable",
        &stable.submit(&device, &queue),
        &expected,
    );
}
