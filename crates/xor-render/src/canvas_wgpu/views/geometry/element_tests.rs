//! 同一Renderer数学Owner的解析oracle；不建立GPU或镜像业务拾取。
use super::*;
use crate::canvas_scene::CanvasLayerMask;
fn camera(orthographic: bool) -> ViewCamera {
    ViewCamera::from_scene(
        CanvasSceneCamera {
            position: [0.; 3],
            target: Some([0., 0., -1.]),
            up: Some([0., 1., 0.]),
            rotation_degrees: [0.; 3],
            cull_mask: CanvasLayerMask::ALL,
            projection: if orthographic {
                CanvasProjection::Orthographic {
                    vertical_size: 4.,
                    near: 1.,
                    far: 9.,
                }
            } else {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 90.,
                    near: 1.,
                    far: 9.,
                }
            },
        },
        [1024, 1024],
    )
    .unwrap()
}
#[test]
fn shared_depth_projection_preserves_old_xy_and_original_ray_bits() {
    for orthographic in [false, true] {
        let view = camera(orthographic);
        for world in [[0., 0., -1.], [0.5, 0.25, -5.], [0., 0., -9.]] {
            let p = view.project_world_depth(world).unwrap();
            assert_eq!(
                view.project_world(world).unwrap().map(f32::to_bits),
                [p[0], p[1]].map(f32::to_bits)
            );
            let back = view.unproject_world(p).unwrap();
            for axis in 0..3 {
                assert!((back[axis] - world[axis]).abs() < 1e-5);
            }
        }
        for uv in [[0., 0.], [0.25, 0.75], [1., 1.]] {
            let old = |z| {
                let x = uv[0] * 2. - 1.;
                let y = 1. - uv[1] * 2.;
                let p = view.inverse_view_projection * Vec4::new(x, y, z, 1.);
                p.truncate() / p.w
            };
            let (a, b) = view.ray_points(uv);
            let bits = |p: Vec3| [p.x, p.y, p.z].map(f32::to_bits);
            assert_eq!(bits(a), bits(old(1.)));
            assert_eq!(bits(b), bits(old(0.)));
        }
    }
}
#[test]
fn perspective_screen_midpoint_uses_ndc_depth_not_world_segment_half() {
    let view = camera(false);
    let a = view.project_world_depth([-1., 0., -2.]).unwrap();
    let b = view.project_world_depth([2., 0., -8.]).unwrap();
    let screen_mid = std::array::from_fn(|i| (a[i] + b[i]) * 0.5);
    let world = view.unproject_world(screen_mid).unwrap();
    for (actual, expected) in world.into_iter().zip([-0.4, 0., -3.2]) {
        assert!((actual - expected).abs() < 1e-5);
    }
    let wrong = view.project_world([0.5, 0., -5.]).unwrap();
    assert!((wrong[0] - screen_mid[0]).abs() > 0.1);
}
#[test]
fn depth_projection_and_unprojection_reject_unproved_clip_ranges() {
    for orthographic in [false, true] {
        let view = camera(orthographic);
        for world in [
            [0., 0., -0.5],
            [0., 0., -10.],
            [0., 0., 1.],
            [f32::NAN, 0., -3.],
        ] {
            assert_eq!(view.project_world_depth(world), None);
        }
        for p in [
            [0.5, 0.5, -0.1],
            [0.5, 0.5, 1.1],
            [-0.1, 0.5, 0.5],
            [0.5, f32::NAN, 0.5],
        ] {
            assert_eq!(view.unproject_world(p), None);
        }
    }
}
