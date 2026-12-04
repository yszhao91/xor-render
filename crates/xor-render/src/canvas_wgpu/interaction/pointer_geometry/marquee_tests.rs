//! 原指针Down/Move/Up/Click批处理：像素查询带与四逻辑DIP启动距离分别验证。
use super::*;
use crate::canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest};
use crate::canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera};
mod support;
use support::*;

#[test]
fn same_point_and_below_four_logical_pixels_stay_ray_clicks() {
    for scale in [1., 1.5, 2.] {
        for size in [[800, 600], [1048, 687], [600, 1200]] {
            let view = view(size);
            let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.).unwrap();
            let units = PointerGeometry::Pixels(&context);
            for end in [[0.5; 2], [0.5 + 3.5 * scale / size[0] as f32, 0.5]] {
                for terminal in [CanvasPointerPhase::Click, CanvasPointerPhase::Up] {
                    let mut controller = SceneInteractionController::default();
                    let output = dispatch(
                        &mut controller,
                        units,
                        &[
                            input(CanvasPointerPhase::Down, [0.5; 2]),
                            input(CanvasPointerPhase::Move, end),
                            input(terminal, end),
                        ],
                    );
                    assert!(output.selection_requested && output.selection_ray.is_some());
                    assert!(output.selection_volume_rays.is_none());
                    assert!(output.selection_workplane_quad.is_none());
                    assert!(output.selection_workplane_point.is_some());
                    assert!(!output.camera_changed && output.object_drag_interactions.is_empty());
                }
            }
        }
    }
}

#[test]
fn horizontal_vertical_and_subpixel_cross_axis_drags_use_the_same_pixel_band() {
    for scale in [1., 1.5, 2.] {
        for size in [[800, 600], [1048, 687], [600, 1200]] {
            let view = view(size);
            let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.).unwrap();
            let units = PointerGeometry::Pixels(&context);
            for (start, end) in [
                ([0.2, 0.5], [0.8, 0.5]),
                ([0.8, 0.5], [0.2, 0.5]),
                ([0.5, 0.2], [0.5, 0.8]),
                ([0.5, 0.8], [0.5, 0.2]),
                ([0.2, 0.5], [0.8, 0.5 + 0.25 / size[1] as f32]),
                ([0.5, 0.8], [0.5 - 0.25 / size[0] as f32, 0.2]),
            ] {
                let corners = units.selection_corners(start, end);
                assert_bounds(corners, size);
                let mut controller = SceneInteractionController::default();
                let begin = dispatch(
                    &mut controller,
                    units,
                    &[input(CanvasPointerPhase::Down, start)],
                );
                assert!(!begin.selection_requested);
                let preview = dispatch(
                    &mut controller,
                    units,
                    &[input(CanvasPointerPhase::Move, end)],
                );
                assert!(!preview.selection_requested);
                let output = dispatch(
                    &mut controller,
                    units,
                    &[input(CanvasPointerPhase::Up, end)],
                );
                assert_rays(&output, corners, units.aspect());
                assert_eq!(
                    output.selection_workplane_quad,
                    preview.selection_preview_workplane_quad
                );
                assert!(output.selection_ray.is_none() && output.selection_requested);
                assert_eq!(output.selection_crossing, end[0] < start[0]);
                let tail = dispatch(
                    &mut controller,
                    units,
                    &[input(CanvasPointerPhase::Click, end)],
                );
                assert!(!tail.selection_requested && tail.selection_volume_rays.is_none());
                // 省略中间Move的同一批Down/Up也必须完成同一查询，不能依赖preview置dragged。
                let coalesced = dispatch(
                    &mut SceneInteractionController::default(),
                    units,
                    &[
                        input(CanvasPointerPhase::Down, start),
                        input(CanvasPointerPhase::Up, end),
                    ],
                );
                assert_eq!(
                    coalesced.selection_volume_rays,
                    output.selection_volume_rays
                );
                assert_eq!(
                    coalesced.selection_workplane_quad,
                    output.selection_workplane_quad
                );
            }
        }
    }
}

#[test]
fn viewport_edge_bands_shift_inward_and_round_outward_without_leaving_the_view() {
    for size in [[1, 1], [1048, 687], [8192, 4096]] {
        let view = view(size);
        let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], 1.5, 6.).unwrap();
        let units = PointerGeometry::Pixels(&context);
        for (start, end) in [
            ([0., 0.2], [0., 0.8]),
            ([1., 0.8], [1., 0.2]),
            ([0.2, 0.], [0.8, 0.]),
            ([0.8, 1.], [0.2, 1.]),
        ] {
            let corners = units.selection_corners(start, end);
            assert_bounds(corners, size);
            for (axis, &value) in start.iter().enumerate() {
                if value == end[axis] && value == 0. {
                    assert_eq!(corners[0][axis].min(corners[2][axis]), 0.);
                }
                if value == end[axis] && value == 1. {
                    assert_eq!(corners[0][axis].max(corners[2][axis]), 1.);
                }
            }
        }
    }
}

#[test]
fn ordinary_rectangles_keep_original_corners_rays_and_crossing_bits() {
    for size in [[800, 600], [1048, 687], [600, 1200]] {
        let view = view(size);
        for scale in [1., 1.5, 2.] {
            let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.).unwrap();
            let units = PointerGeometry::Pixels(&context);
            for (start, end) in [([0.2, 0.3], [0.8, 0.9]), ([0.8, 0.9], [0.2, 0.3])] {
                let corners = [start, [end[0], start[1]], end, [start[0], end[1]]];
                assert_eq!(units.selection_corners(start, end), corners);
                let inputs = [
                    input(CanvasPointerPhase::Down, start),
                    input(CanvasPointerPhase::Up, end),
                ];
                let output = dispatch(&mut SceneInteractionController::default(), units, &inputs);
                let legacy = dispatch(
                    &mut SceneInteractionController::default(),
                    PointerGeometry::Legacy(units.aspect()),
                    &inputs,
                );
                assert_rays(&output, corners, units.aspect());
                assert_eq!(output.selection_volume_rays, legacy.selection_volume_rays);
                assert_eq!(
                    output.selection_workplane_quad,
                    legacy.selection_workplane_quad
                );
                assert_eq!(output.selection_crossing, legacy.selection_crossing);
            }
        }
    }
}

#[test]
fn legacy_without_pixel_context_preserves_its_original_narrow_rectangle() {
    let units = PointerGeometry::Legacy(4. / 3.);
    let start = [0.2, 0.5];
    let end = [0.8, 0.5];
    assert_eq!(
        units.selection_corners(start, end),
        [start, end, end, start]
    );
    let output = dispatch(
        &mut SceneInteractionController::default(),
        units,
        &[
            input(CanvasPointerPhase::Down, start),
            input(CanvasPointerPhase::Up, end),
        ],
    );
    let rays = output.selection_volume_rays.unwrap();
    assert_eq!(rays[0], rays[3]);
    assert_eq!(rays[1], rays[2]);
}

#[test]
fn navigation_and_workplane_selection_share_the_same_band_but_not_click_metadata() {
    let view = view([1048, 687]);
    let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], 1.5, 6.).unwrap();
    let units = PointerGeometry::Pixels(&context);
    for (start, end) in [([0.2, 0.5], [0.8, 0.5]), ([0.5, 0.8], [0.5, 0.2])] {
        let inputs = [
            input(CanvasPointerPhase::Down, start),
            input(CanvasPointerPhase::Move, end),
            input(CanvasPointerPhase::Up, end),
        ];
        let nav = dispatch_mode(
            &mut SceneInteractionController::default(),
            units,
            &inputs,
            CanvasInteractionMode::Navigate,
        );
        let workplane = dispatch(&mut SceneInteractionController::default(), units, &inputs);
        assert_eq!(nav.selection_volume_rays, workplane.selection_volume_rays);
        assert_eq!(nav.selection_crossing, workplane.selection_crossing);
        assert!(nav.selection_workplane_quad.is_none());
    }
    let click = dispatch_mode(
        &mut SceneInteractionController::default(),
        units,
        &[
            input(CanvasPointerPhase::Down, [0.5; 2]),
            input(CanvasPointerPhase::Click, [0.5; 2]),
        ],
        CanvasInteractionMode::Navigate,
    );
    assert!(click.selection_requested && click.selection_ray.is_some());
    assert!(click.selection_volume_rays.is_none() && click.selection_workplane_quad.is_none());
}
