//! 实际View/Orbit两消费者保持同一Reverse-Z near/far合同，不启动GPU。
use super::super::ViewCamera;
use crate::{
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::camera::OrbitCamera,
};

#[test]
fn explicit_and_legacy_camera_projection_reject_points_before_near_and_after_far() {
    for orthographic in [false, true] {
        let source = CanvasSceneCamera {
            position: [0.; 3],
            target: Some([0., 0., -1.]),
            rotation_degrees: [0.; 3],
            up: Some([0., 1., 0.]),
            cull_mask: CanvasLayerMask::ALL,
            projection: if orthographic {
                CanvasProjection::Orthographic {
                    vertical_size: 2.,
                    near: 1.,
                    far: 9.,
                }
            } else {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 60.,
                    near: 1.,
                    far: 9.,
                }
            },
        };
        let view = ViewCamera::from_scene(source, [1024, 512]).unwrap();
        let mut orbit = OrbitCamera::default();
        orbit.apply_validated_view_camera(view);
        for depth in [1., 5., 9.] {
            assert_eq!(view.project_world([0., 0., -depth]), Some([0.5; 2]));
            assert_eq!(orbit.project_world([0., 0., -depth], 2.), Some([0.5; 2]));
        }
        for point in [
            [0., 0., -0.5],
            [0., 0., -10.],
            [0., 0., 1.],
            [0., 0., f32::NAN],
        ] {
            assert_eq!(view.project_world(point), None, "{source:?}: {point:?}");
            assert_eq!(
                orbit.project_world(point, 2.),
                None,
                "{source:?}: {point:?}"
            );
        }
    }
}
