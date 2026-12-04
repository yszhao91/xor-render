//! 固定几何及真实相机往返；显式原门槛缩小不能被保留历史拖延。
use super::*;

#[test]
#[ignore = "真实GPU：公开Canvas的GPU滞回进入/保留/立即细化及实际Args/Visible/显式几何图像"]
fn public_lod_gpu_hysteresis_error_band_and_shrinking_threshold() {
    let (device, queue) = device(false);
    let assets = fixture::assets();
    let requests = [support::view("persistent", 0)];
    let mut renderer = fixture::renderer(&device, &support::scene(4.0), &assets, support::config());
    for (index, size, expected) in [
        (0, 4.0, 0),
        (1, 5.0, 1),
        (2, 4.0, 1),
        (3, 4.1, 1),
        (4, 3.0, 0),
        (5, 4.0, 0),
        (6, 5.0, 1),
    ] {
        let exact_pixels = 65.0_f64 * 0.125 / f64::from(size);
        // 独立解析输入有明显裕量；不是重新实现GPU interval。
        if size == 5.0 {
            assert!(exact_pixels < 1.9);
        }
        if size == 4.0 {
            assert!(exact_pixels > 2.0 && exact_pixels < 2.2);
        }
        if size == 3.0 {
            assert!(exact_pixels > 2.6);
        }
        let state = support::verify(
            &mut renderer,
            &device,
            &queue,
            &support::scene(size),
            &requests,
            &[expected],
            &format!("lod-hysteresis-band-{index}"),
        );
        let row = support::history_row(&state, 0);
        assert_eq!(row[3], expected);
        assert_eq!(&row[6..], &[1, 0]);
    }
    // 当前视口、当前来源保持；仅合法阈值缩小，本帧必须立刻选细层。
    renderer.scene.config.mesh_lod_screen_error_pixels = 1.5;
    let refined = support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(5.0),
        &requests,
        &[0],
        "lod-hysteresis-threshold-shrink",
    );
    assert_eq!(support::history_row(&refined, 0)[3], 0);
    renderer.scene.config.mesh_lod_screen_error_pixels = 2.5;
    support::verify(
        &mut renderer,
        &device,
        &queue,
        &support::scene(4.0),
        &requests,
        &[0],
        "lod-hysteresis-threshold-restored-cold",
    );
}
