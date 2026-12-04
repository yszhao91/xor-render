//! 实际slot和全Canvas坐标；viewport外clear0是独立区域期望，不是query包围证明。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实GPU：两个非零origin/不等aspect视口使用实际SceneUniform slot，外部严格clear0"]
fn actual_dual_nonzero_viewports_match_main_depth_only_inside_each_original_rect() {
    let (device, queue) = device(false);
    let extent = [97, 65];
    let views = [
        OcclusionViewDesc {
            slot: 0,
            rect: [7, 5, 31, 23],
        },
        OcclusionViewDesc {
            slot: 1,
            rect: [45, 11, 39, 37],
        },
    ];
    let mut snapshot = fixture::cubes(9);
    for (i, object) in snapshot.objects.iter_mut().enumerate() {
        object.position = [(i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0, 0.0];
        object.scale = [0.6; 3];
    }
    let renderer = preparation::prepare(
        &device,
        &queue,
        &snapshot,
        &Default::default(),
        extent,
        &views,
        CanvasGizmoMode::Hidden,
    );
    let mut state = encoding::producer(&device, &renderer, extent, &views);
    let mut pool = FrameUploadPool::new(&device, 65536, 16);
    let encoded = encoding::record(
        &device, &renderer, &mut state, &mut pool, extent, &views, true,
    );
    let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
    let rejected = BTreeSet::new();
    evidence::save(
        "dual-origin",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &rejected,
        "actual original request slot0/1 and unequal aspect; main reference covers both disjoint rectangles",
    );
    oracle::selection(&result, &renderer, &snapshot, &rejected);
    oracle::views(&result, &views, true);
    for view in &result.views {
        assert!(
            view.depth.iter().any(|&bits| f32::from_bits(bits) > 0.0),
            "每slot必须实际画入Opaque geometry"
        );
    }
    assert_eq!(result.work.depth.len(), 2);
}

#[test]
#[ignore = "真实GPU：视锥外实际来源仍通过seed资格，光栅裁剪后全部depth/HZB为clear0"]
fn outside_geometry_is_not_cpu_culled_or_mistaken_for_a_depth_write() {
    let (device, queue) = device(false);
    let extent = [17, 11];
    let views = fixture::views(extent);
    let mut snapshot = fixture::cubes(1);
    snapshot.objects[0].position = [100.0, 100.0, 0.0];
    let renderer = preparation::prepare(
        &device,
        &queue,
        &snapshot,
        &Default::default(),
        extent,
        &views,
        CanvasGizmoMode::Hidden,
    );
    let mut state = encoding::producer(&device, &renderer, extent, &views);
    let mut pool = FrameUploadPool::new(&device, 65536, 16);
    let encoded = encoding::record(
        &device, &renderer, &mut state, &mut pool, extent, &views, true,
    );
    let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
    let rejected = BTreeSet::new();
    evidence::save(
        "outside-geometry",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &rejected,
        "source position100 outside known orthographic extent; CS qualification keeps it, actual raster emits no fragments",
    );
    oracle::selection(&result, &renderer, &snapshot, &rejected);
    oracle::views(&result, &views, true);
    assert_eq!(result.catalog.as_ref().unwrap()[3][1], 1);
    for view in &result.views {
        assert!(view.depth.iter().all(|&v| v == 0.0_f32.to_bits()));
    }
}
