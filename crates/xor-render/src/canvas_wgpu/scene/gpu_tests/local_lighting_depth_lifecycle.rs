//! 深度目录和灯表的中间取消、容量增长/收缩及全部取消后的真实HDR恢复。
use super::super::*;
use super::support::{assert_depth, compare, encode, fixture, full_view, renderer};

#[test]
#[ignore = "真实GPU：深度灯表1024扩容、中间取消、按序提交及全部取消恢复的HDR版本一致"]
fn depth_candidates_survive_partial_and_full_cancel_without_cross_frame_hdr() {
    let (device, queue) = device(false);
    let (mut scene, assets) = fixture(33, false);
    let mut z = renderer(&device, &scene, &assets, true);
    let requests = full_view();
    encode(&mut z, &device, &queue, &requests).submit(&device, &queue);

    scene.lights[32].color = [1.0, 0.1, 0.1];
    z.set_scene(&scene);
    let first_scene = scene.clone();
    let first = encode(&mut z, &device, &queue, &requests);
    assert_depth(&first, 33, 1);
    assert_eq!(first.lighting.uploaded_light_bytes, 64);

    scene.lights = fixture(1024, false).0.lights;
    z.set_scene(&scene);
    let cancelled = encode(&mut z, &device, &queue, &requests);
    assert_depth(&cancelled, 1024, 1);
    let retained = cancelled.lighting.tile_mask_capacity_bytes;
    let retained_table = cancelled.lighting.light_table_capacity_bytes;
    scene.lights = fixture(33, false).0.lights;
    scene.lights[32].color = [0.1, 1.0, 0.1];
    z.set_scene(&scene);
    let last = encode(&mut z, &device, &queue, &requests);
    assert_depth(&last, 33, 1);
    assert_eq!(
        last.lighting.tile_mask_capacity_bytes, retained,
        "原bitmap缩小且灯表同分配时保留已付费物理容量"
    );
    assert_eq!(
        last.lighting.tile_mask_capacity_bytes,
        last.expected_mask_bytes
    );
    assert_eq!(last.lighting.light_table_capacity_bytes, retained_table);
    drop(cancelled);

    let (first_command, first_readback) = first.finish();
    let (last_command, last_readback) = last.finish();
    queue.submit([first_command, last_command]);
    for (phase, readback, snapshot) in [
        ("depth-delayed-first", first_readback, first_scene),
        ("depth-cancelled-growth-later", last_readback, scene.clone()),
    ] {
        let mut xy = renderer(&device, &snapshot, &assets, false);
        let reference = encode(&mut xy, &device, &queue, &requests).submit(&device, &queue);
        compare(phase, &reference, &readback.capture(&device, &queue));
    }

    scene.lights[32].color = [0.1, 0.1, 1.0];
    z.set_scene(&scene);
    let cancelled_first = encode(&mut z, &device, &queue, &requests);
    scene.lights = fixture(1024, false).0.lights;
    z.set_scene(&scene);
    let cancelled_last = encode(&mut z, &device, &queue, &requests);
    drop(cancelled_first);
    drop(cancelled_last);
    scene.lights = fixture(33, false).0.lights;
    scene.lights[32].color = [0.9, 0.5, 0.1];
    z.set_scene(&scene);
    let restored = encode(&mut z, &device, &queue, &requests);
    assert_depth(&restored, 33, 1);
    let mut xy = renderer(&device, &scene, &assets, false);
    let reference = encode(&mut xy, &device, &queue, &requests).submit(&device, &queue);
    compare(
        "depth-all-cancelled-restored",
        &reference,
        &restored.submit(&device, &queue),
    );
    let stable = encode(&mut z, &device, &queue, &requests);
    assert_depth(&stable, 33, 1);
    assert_eq!(stable.lighting.uploaded_light_bytes, 0);
    compare(
        "depth-restored-stable",
        &reference,
        &stable.submit(&device, &queue),
    );
}
