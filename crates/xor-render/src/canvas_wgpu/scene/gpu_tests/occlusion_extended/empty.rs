//! 空目录、交互保护的清深度与样式停用是不同事实；公共set不是逐view可见数。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

#[test]
#[ignore = "真实GPU：空Scene没有selection目录，但真实Reverse-Z depth清0与每个NPOT mip均为0"]
fn empty_scene_has_no_seed_buffers_and_actual_clear_min_work_remains() {
    let (device, queue) = device(false);
    let extent = [17, 11];
    let views = fixture::views(extent);
    let snapshot = CanvasSceneSnapshot {
        camera: Some(fixture::camera(false)),
        ..Default::default()
    };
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
        "empty-scene",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &rejected,
        "no catalog: clear-only raster + actual HZB work",
    );
    assert!(result.catalog.is_none());
    assert_eq!(result.work.selection, 0);
    assert_eq!(result.work.depth, [0]);
    oracle::selection(&result, &renderer, &snapshot, &rejected);
    oracle::views(&result, &views, true);
    assert!(result.views[0]
        .depth
        .iter()
        .all(|&v| v == 0.0_f32.to_bits()));
    assert!(state.stats().recorded);
}

#[test]
#[ignore = "真实GPU：129交互来源全保留公共set，Scene深度与全部HZB仍严格clear0"]
fn all_interactive_candidates_keep_public_set_but_scene_depth_is_clear() {
    let (device, queue) = device(false);
    let extent = [17, 11];
    let views = fixture::views(extent);
    let mut snapshot = fixture::cubes(129);
    for object in &mut snapshot.objects {
        object.selected = true;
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
        &device, &renderer, &mut state, &mut pool, extent, &views, false,
    );
    let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
    let rejected = BTreeSet::new();
    evidence::save(
        "all-interaction",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &rejected,
        "129 real candidates remain in public GPU set; Scene depth and every HZB mip remain clear by edit protection",
    );
    assert_eq!(state.stats().seed_candidates, 129);
    assert_eq!(result.work.selection, 2);
    oracle::selection(&result, &renderer, &snapshot, &rejected);
    oracle::views(&result, &views, false);
    assert!(result.views[0]
        .depth
        .iter()
        .all(|&v| v == 0.0_f32.to_bits()));
}

#[test]
#[ignore = "真实GPU：实际Canvas Wireframe正常绘制后M1停止且无新GPU资源/Frame票据"]
fn actual_wireframe_display_is_observed_and_never_builds_solid_seed_depth() {
    let (device, queue) = device(false);
    let extent = [17, 11];
    let views = fixture::views(extent);
    let snapshot = fixture::cubes(3);
    let mut renderer = preparation::prepare(
        &device,
        &queue,
        &snapshot,
        &Default::default(),
        extent,
        &views,
        CanvasGizmoMode::Hidden,
    );
    renderer.set_display_style(CanvasDisplayStyle::Wireframe);
    preparation::render(&mut renderer, &device, &queue, extent, &views);
    let mut state = encoding::producer(&device, &renderer, extent, &views);
    let mut pool = FrameUploadPool::new(&device, 65536, 16);
    let encoded = encoding::record(
        &device, &renderer, &mut state, &mut pool, extent, &views, false,
    );
    let result = capture::capture(&device, &queue, &renderer, &state, encoded, extent);
    evidence::save(
        "actual-wireframe",
        &device,
        &renderer,
        &snapshot,
        &views,
        &result,
        &BTreeSet::new(),
        "actual public display=Wireframe; no producer allocations, passes, or read tickets; source tables only observed",
    );
    assert!(!state.has_render_work());
    assert!(!state.stats().recorded);
    assert!(state.stats().unsupported_reason.is_some());
    assert_eq!(state.stats().live_capacity_bytes, 0);
    assert!(result.views.is_empty() && result.catalog.is_none());
    assert_eq!(result.work.selection, 0);
    assert_eq!(result.work.depth, [0]);
    assert_eq!(result.work.pyramid, [0]);
    assert_eq!(pool.test_last_read_resource_count(), 0);
}
