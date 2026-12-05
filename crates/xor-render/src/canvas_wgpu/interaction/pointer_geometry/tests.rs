//! 真实像素与解析相机oracle，不借被测AABB或另一个像素距离器生成预期。
use super::*;
use crate::canvas::{PhysicalCanvasRect, RenderCanvasProfile, RenderCanvasRequest};
use crate::canvas_scene::{
    CanvasProjection, CanvasSceneCamera, CanvasSceneObject, CanvasSceneShape,
};

fn view(width: u32, height: u32) -> RenderCanvasRequest {
    RenderCanvasRequest {
        id: "unified-aperture".into(),
        rect: PhysicalCanvasRect::new(20, 40, width, height),
        profile: RenderCanvasProfile::Cad,
        clear_color: [0.; 4],
        auxiliary_outputs: Default::default(),
        view_camera: None,
    }
}
fn camera(depth: f32, perspective: bool, vertical_size: f32) -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(CanvasSceneCamera {
        position: [0., 0., depth],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        projection: if perspective {
            CanvasProjection::Perspective {
                vertical_fov_degrees: 60.,
                near: 0.01,
                far: 1000.,
            }
        } else {
            CanvasProjection::Orthographic {
                vertical_size,
                near: 0.01,
                far: 1000.,
            }
        },
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
    });
    camera
}
fn click(pointer: [f32; 2]) -> CanvasPointerInput {
    CanvasPointerInput {
        phase: CanvasPointerPhase::Click,
        button: Some(CanvasPointerButton::Left),
        normalized_x: pointer[0],
        normalized_y: pointer[1],
        delta_x: 0.,
        delta_y: 0.,
        modifiers: Default::default(),
    }
}
#[test]
fn six_logical_pixels_for_points_and_curves_survive_dpi_view_size_and_camera_scale() {
    for scale in [1., 1.5, 2.] {
        for (width, height) in [(800., 600.), (1600., 900.), (600., 1200.)] {
            let view = view((width * scale) as u32, (height * scale) as u32);
            for (perspective, vertical_size) in
                [(false, 0.01), (false, 8.), (false, 800.), (true, 8.)]
            {
                for depth in [2., 20., 200.] {
                    let camera = camera(depth, perspective, vertical_size);
                    for point in [false, true] {
                        let mut object = CanvasSceneObject::new("proxy", CanvasSceneShape::Sphere);
                        object.renderable = false;
                        object.pick_path = if point {
                            vec![[0.; 3]]
                        } else {
                            vec![[0., -1., 0.], [0., 1., 0.]]
                        };
                        let scene = CanvasSceneSnapshot {
                            objects: vec![object],
                            ..Default::default()
                        };
                        for (offset, expected) in [(5.5, true), (6.5, false)] {
                            let pointer = [0.5 + offset / width, 0.5];
                            let context =
                                CanvasPixelQueryContext::try_new(&view, pointer, scale, 6.)
                                    .unwrap();
                            let read = super::super::pointer_target_with_pixel_context(
                                camera, &scene, &context,
                            );
                            assert_eq!(
                                read.picked_object_id.is_some(),
                                expected,
                                "scale={scale}, viewport={width}/{height}, depth={depth}, perspective={perspective}, point={point}, offset={offset}"
                            );
                            let mut actual_camera = camera;
                            let actual = SceneInteractionController::default()
                                .handle_inputs_with_geometry(
                                    &mut actual_camera,
                                    &scene,
                                    (CanvasGizmoMode::Hidden, CanvasInteractionMode::Navigate),
                                    &[click(pointer)],
                                    PointerGeometry::Pixels(&context),
                                );
                            assert_eq!(actual.picked_object_id, read.picked_object_id);
                            assert_eq!(actual.pointer_pixel_context, Some(context));
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn aperture_world_length_tracks_orthographic_size_and_perspective_depth() {
    for scale in [1., 2.] {
        for height in [600., 1200.] {
            let view = view((800. * scale) as u32, (height * scale) as u32);
            let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.).unwrap();
            let units = PointerGeometry::Pixels(&context);
            for (perspective, vertical_size) in
                [(false, 0.01), (false, 8.), (false, 800.), (true, 8.)]
            {
                for depth in [2., 20., 200.] {
                    let camera = camera(depth, perspective, vertical_size);
                    let adjacent = project_workplane(
                        camera,
                        units.adjacent([0.5; 2]),
                        units.aspect(),
                        [0.; 3],
                        [0., 0., 1.],
                    )
                    .unwrap();
                    let expected = if perspective {
                        2. * f64::from(depth) * core::f64::consts::FRAC_PI_6.tan() * 6.
                            / f64::from(height)
                    } else {
                        f64::from(vertical_size) * 6. / f64::from(height)
                    };
                    assert!((f64::from(adjacent[0]) - expected).abs() < expected * 0.001);
                }
            }
        }
    }
}
#[test]
fn drag_threshold_is_logical_pixels_in_both_axes_not_a_fraction_of_view_height() {
    for scale in [1., 1.5, 2.] {
        for (width, height) in [(400., 300.), (1600., 1200.)] {
            let view = view((width * scale) as u32, (height * scale) as u32);
            let context = CanvasPixelQueryContext::try_new(&view, [0.5; 2], scale, 6.).unwrap();
            let units = PointerGeometry::Pixels(&context);
            for preview in [false, true] {
                assert!(!units.dragged([0.5; 2], [0.5 + 3.5 / width, 0.5], preview));
                assert!(units.dragged([0.5; 2], [0.5 + 4.5 / width, 0.5], preview));
                assert!(!units.dragged([0.5; 2], [0.5, 0.5 + 3.5 / height], preview));
                assert!(units.dragged([0.5; 2], [0.5, 0.5 + 4.5 / height], preview));
            }
        }
    }
}
