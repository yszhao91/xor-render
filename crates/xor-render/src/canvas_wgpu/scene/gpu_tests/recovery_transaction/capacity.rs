//! 同一真实设备验证64/128KiB总暂存准入；后期拒绝必须退款全部未来资源。
use super::super::resident_texture::fixtures;
use super::*;

#[test]
#[ignore = "真实GPU：权威恢复总暂存64/128KiB、两种实例ABI、重复拒绝和修正重试与fresh逐字节一致"]
fn recovery_total_staging_is_atomic_at_64_and_128_kib_for_both_instance_abis() {
    for storage in [true, false] {
        let (device, queue) = support::gpu_device(storage);
        for quota in [65536, 131072] {
            let config = support::config(quota);
            let base = fixtures::scene();
            let red = fixtures::assets([180, 30, 20, 255], 1, [37, 19], false);
            let blue = fixtures::assets([30, 20, 180, 255], 2, [37, 19], false);
            let mut renderer = support::configured(&device, &base, &red, config);
            support::assert_layout(&renderer, storage);
            support::draw(&mut renderer, &device, &queue, [64, 64]);
            assert_eq!(renderer.diagnostics().upload_pool_reserved_bytes, 65536);
            support::settle(&mut renderer, &device);
            drop(frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap());
            support::assert_rebuild(&mut renderer, &device);
            let expanded = support::expanded(&base, 512);
            renderer.set_assets(&blue);
            renderer.set_scene(&expanded);
            let frozen = state::FrozenState::capture(&renderer, &base);
            let gpu_before = raw::tables(&renderer, &device, &queue);
            let bytes = support::planned_bytes(&mut renderer, &device, [96, 96]);
            assert!(
                bytes > 65536 && bytes <= 131072,
                "完整计划应跨越64/128KiB实边界：{bytes}"
            );
            frozen.assert_unchanged(&renderer);
            if quota == 65536 {
                for _ in 0..2 {
                    assert!(
                        matches!(support::rejection(&mut renderer,&device,&queue,[96,96]),CanvasRenderError::UploadBudgetExceeded {requested_bytes,max_bytes:65536,..} if requested_bytes==bytes)
                    );
                    frozen.assert_unchanged(&renderer);
                    assert_eq!(raw::tables(&renderer, &device, &queue), gpu_before);
                    support::assert_rebuild(&mut renderer, &device);
                }
                let smaller = support::expanded(&base, 64);
                renderer.set_scene(&smaller);
                assert!(support::planned_bytes(&mut renderer, &device, [96, 96]) <= 65536);
                drop(frozen);
                let actual = support::draw(&mut renderer, &device, &queue, [96, 96]);
                let expected = support::fresh(&device, &queue, &smaller, &blue, config, [96, 96]);
                support::compare(
                    &format!("recovery-64-retry-storage{storage}"),
                    &actual,
                    &expected,
                );
            } else {
                drop(frozen);
                let actual = support::draw(&mut renderer, &device, &queue, [96, 96]);
                assert_eq!(renderer.diagnostics().upload_pool_reserved_bytes, 131072);
                assert!(renderer.diagnostics().uploaded_instance_bytes >= 512 * 128);
                let expected = support::fresh(&device, &queue, &expanded, &blue, config, [96, 96]);
                support::compare(
                    &format!("recovery-128-storage{storage}"),
                    &actual,
                    &expected,
                );
            }
            raw::asset(
                &renderer,
                &device,
                &queue,
                &blue,
                &format!("recovery-capacity-{quota}-storage{storage}"),
            );
            support::assert_settled(&mut renderer, &device);
        }
    }
}
