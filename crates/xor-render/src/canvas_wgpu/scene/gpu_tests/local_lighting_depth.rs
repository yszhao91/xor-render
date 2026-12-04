//! XY与XY∩Z真实生产HDR对照，启用状态必须来自实际执行诊断。
use super::*;
use support::{assert_depth, compare, encode, fixture, full_view, renderer, request};

#[path = "local_lighting_depth_lifecycle.rs"]
mod lifecycle;
#[path = "local_lighting_depth_support.rs"]
pub(super) mod support;

#[test]
#[ignore = "真实GPU：33/1024点聚光、near/eye边缘、正交far100000的XY/Z逐像素HDR一致"]
fn depth_candidates_preserve_hdr_for_word_boundaries_and_projection_domains() {
    let (device, queue) = device(false);
    for count in [33, 1024] {
        for orthographic in [false, true] {
            let (mut scene, assets) = fixture(count, orthographic);
            let mut xy = renderer(&device, &scene, &assets, false);
            let mut z = renderer(&device, &scene, &assets, true);
            let requests = full_view();
            let pending_xy = encode(&mut xy, &device, &queue, &requests);
            assert!(!pending_xy.lighting.depth_clustering);
            assert_eq!(pending_xy.lighting.depth_slices, 0);
            let reference = pending_xy.submit(&device, &queue);
            let pending_z = encode(&mut z, &device, &queue, &requests);
            assert_depth(&pending_z, count, 1);
            let initial = pending_z.submit(&device, &queue);
            let label = format!("depth-count{count}-ortho{orthographic}");
            compare(&label, &reference, &initial);

            let stable = encode(&mut z, &device, &queue, &requests);
            assert_depth(&stable, count, 1);
            assert_eq!(stable.lighting.uploaded_light_bytes, 0);
            compare(
                &(label.clone() + "-stable"),
                &reference,
                &stable.submit(&device, &queue),
            );

            // 修改第33/1024行，既检验64B局部上传，也证明最后一个词中的灯参与HDR。
            scene.lights[count - 1].color = [1.0, 0.1, 0.1];
            xy.set_scene(&scene);
            z.set_scene(&scene);
            let changed_xy = encode(&mut xy, &device, &queue, &requests).submit(&device, &queue);
            let changed_z = encode(&mut z, &device, &queue, &requests);
            assert_depth(&changed_z, count, 1);
            assert_eq!(changed_z.lighting.uploaded_light_bytes, 64);
            let changed_z = changed_z.submit(&device, &queue);
            assert_ne!(initial.hdr, changed_z.hdr, "最后一行灯必须影响真实HDR");
            compare(&(label + "-tail64B"), &changed_xy, &changed_z);
        }
    }
}

#[test]
#[ignore = "真实GPU：双视口Z候选、裁剪/空slot与目录缓存缩小的生产HDR一致"]
fn depth_candidates_preserve_hdr_for_multiple_clipped_views_and_cache_reuse() {
    let (device, queue) = device(false);
    let (scene, assets) = fixture(33, false);
    let mut xy = renderer(&device, &scene, &assets, false);
    let mut z = renderer(&device, &scene, &assets, true);
    let views = [
        request("empty", PhysicalCanvasRect::new(0, 0, 0, 64)),
        request("outside", PhysicalCanvasRect::new(128, 0, 64, 64)),
        request("left", PhysicalCanvasRect::new(0, 0, 32, 64)),
        request("right-clipped", PhysicalCanvasRect::new(32, 0, 80, 64)),
    ];
    let reference = encode(&mut xy, &device, &queue, &views).submit(&device, &queue);
    let actual = encode(&mut z, &device, &queue, &views);
    assert_depth(&actual, 33, 2);
    let retained = actual.lighting.tile_mask_capacity_bytes;
    compare(
        "depth-two-clipped-views",
        &reference,
        &actual.submit(&device, &queue),
    );
    let small = [
        request("left-small", PhysicalCanvasRect::new(0, 0, 16, 32)),
        request("right-small", PhysicalCanvasRect::new(16, 0, 16, 32)),
    ];
    let reference = encode(&mut xy, &device, &queue, &small).submit(&device, &queue);
    let actual = encode(&mut z, &device, &queue, &small);
    assert_depth(&actual, 33, 2);
    assert_eq!(actual.lighting.uploaded_light_bytes, 0);
    assert_eq!(
        actual.lighting.tile_mask_capacity_bytes, retained,
        "原bitmap缩小复用真实物理容量，不创建目录slab"
    );
    assert_eq!(
        actual.lighting.tile_mask_capacity_bytes,
        actual.expected_mask_bytes
    );
    compare(
        "depth-two-reused-views",
        &reference,
        &actual.submit(&device, &queue),
    );
}
