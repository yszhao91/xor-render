//! 非有限权威输入必须先拒绝，旧GPU表/资产/目标与CPU镜像可继续完整恢复。
use super::super::resident_texture::fixtures;
use super::*;

#[test]
#[ignore = "真实GPU：取消恢复时非法源重复拒绝保留全域，修正源后全mip和HDR与fresh一致"]
fn invalid_authoritative_source_preserves_every_domain_until_corrected() {
    for storage in [true, false] {
        let (device, queue) = support::gpu_device(storage);
        let config = support::config(131072);
        let base = fixtures::scene();
        let red = fixtures::assets([180, 30, 20, 255], 1, [37, 19], true);
        let blue = fixtures::assets([30, 20, 180, 255], 2, [37, 19], true);
        let mut renderer = support::configured(&device, &base, &red, config);
        support::assert_layout(&renderer, storage);
        support::draw(&mut renderer, &device, &queue, [64, 64]);
        support::settle(&mut renderer, &device);
        drop(frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap());
        support::assert_rebuild(&mut renderer, &device);
        let mut invalid = base.clone();
        invalid.objects[0].position[0] = f32::INFINITY;
        renderer.set_assets(&blue);
        renderer.set_scene(&invalid);
        let frozen = state::FrozenState::capture(&renderer, &base);
        let old_gpu = raw::tables(&renderer, &device, &queue);
        for attempt in 0..2 {
            assert!(
                matches!(support::rejection(&mut renderer,&device,&queue,[80,80]),CanvasRenderError::InvalidSceneInstance {object_id,..} if object_id==invalid.objects[0].id)
            );
            frozen.assert_unchanged(&renderer);
            assert_eq!(raw::tables(&renderer, &device, &queue), old_gpu);
            raw::asset(
                &renderer,
                &device,
                &queue,
                &red,
                &format!("recovery-invalid-old-storage{storage}-{attempt}"),
            );
            support::assert_rebuild(&mut renderer, &device);
        }
        invalid.objects[0].position[0] = 0.2;
        renderer.set_scene(&invalid);
        drop(frozen);
        let actual = support::draw(&mut renderer, &device, &queue, [80, 80]);
        let expected = support::fresh(&device, &queue, &invalid, &blue, config, [80, 80]);
        support::compare(
            &format!("recovery-invalid-retry-storage{storage}"),
            &actual,
            &expected,
        );
        raw::asset(
            &renderer,
            &device,
            &queue,
            &blue,
            &format!("recovery-invalid-blue-storage{storage}"),
        );
        support::assert_settled(&mut renderer, &device);
    }
}
