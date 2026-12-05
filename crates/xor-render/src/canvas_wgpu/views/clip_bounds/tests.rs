//! 解析轴向相机和实际f32投影的独立覆盖控制；不以加速候选自己证明自己。
use super::*;
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera};
use crate::canvas_wgpu::views::ViewCamera;
use rcmg_game::Vec4;
fn camera(perspective: bool) -> ViewCamera {
    ViewCamera::from_scene(
        CanvasSceneCamera {
            position: [0.; 3],
            rotation_degrees: [0.; 3],
            target: Some([0., 0., -1.]),
            up: Some([0., 1., 0.]),
            projection: if perspective {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 90.,
                    near: 1.,
                    far: 9.,
                }
            } else {
                CanvasProjection::Orthographic {
                    vertical_size: 4.,
                    near: 1.,
                    far: 9.,
                }
            },
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        },
        [1024, 1024],
    )
    .unwrap()
}
#[test]
fn pixel_clip_bounds_cover_actual_f32_projection_for_perspective_orthographic_and_affine_models() {
    let models = [
        Mat4::IDENTITY,
        crate::canvas_scene::instance_transform(
            [0.05, -0.05, -1.],
            [0., 0., 25.],
            [-2., 0.5, 1.25],
        ),
    ];
    for perspective in [false, true] {
        let view = camera(perspective);
        for model in models {
            let vp = view.view_projection * model;
            let xy = [[-0.125, -0.125], [0.125, 0.125]];
            let actual = bounds(vp, xy).unwrap();
            let mut covered = 0usize;
            for z in [-1., -2., -4., -8.] {
                for x in [-0.1, 0., 0.1] {
                    for y in [-0.1, 0., 0.1] {
                        let world = model * Vec4::new(x, y, z, 1.);
                        let clip = view.view_projection * world;
                        let ndc = [clip.x / clip.w, clip.y / clip.w, clip.z / clip.w];
                        if clip.w > 0.
                            && (-0.125..=0.125).contains(&ndc[0])
                            && (-0.125..=0.125).contains(&ndc[1])
                            && (0.0..=1.0).contains(&ndc[2])
                        {
                            covered += 1;
                            assert!([x, y, z]
                                .into_iter()
                                .enumerate()
                                .all(|(i, v)| actual[0][i] <= f64::from(v)
                                    && actual[1][i] >= f64::from(v)));
                        }
                    }
                }
            }
            assert!(covered > 0);
        }
    }
    let ortho = bounds(
        camera(false).view_projection,
        [[-0.125, -0.125], [0.125, 0.125]],
    )
    .unwrap();
    for (&lower, &upper) in ortho[0].iter().zip(ortho[1].iter()).take(2) {
        assert!(lower <= -0.25 && upper >= 0.25);
        assert!(upper - lower < 0.501);
    }
    assert!(ortho[0][2] <= -9. && ortho[1][2] >= -1.);
}
#[test]
fn pixel_clip_unknown_and_inverted_regions_are_not_empty_candidates() {
    assert!(bounds(Mat4::ZERO, [[-1., -1.], [1., 1.]]).is_none());
    assert!(bounds(Mat4::IDENTITY, [[1., 0.], [-1., 1.]]).is_none());
    assert!(bounds(Mat4::IDENTITY, [[f64::NAN, 0.], [1., 1.]]).is_none());
    let full = bounds(camera(true).view_projection, [[-1., -1.], [1., 1.]]).unwrap();
    let small = bounds(
        camera(true).view_projection,
        [[-0.125, -0.125], [0.125, 0.125]],
    )
    .unwrap();
    assert!((0..3).all(|i| full[0][i] <= small[0][i] && full[1][i] >= small[1][i]));
}
