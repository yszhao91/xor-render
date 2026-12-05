//! 独立解析深度/屏幕覆盖控制；不把源码测试称为实际Renderer或性能通过。
use super::*;
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera};
use crate::canvas_wgpu::views::ViewCamera;
use rcmg_game::Vec4;

fn camera(perspective: bool) -> Mat4 {
    ViewCamera::from_scene(
        CanvasSceneCamera {
            position: [0., 0., 10.],
            rotation_degrees: [0.; 3],
            target: Some([0., 0., 0.]),
            up: Some([0., 1., 0.]),
            projection: if perspective {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 60.,
                    near: 0.01,
                    far: 100.,
                }
            } else {
                CanvasProjection::Orthographic {
                    vertical_size: 10.,
                    near: 0.01,
                    far: 100.,
                }
            },
            cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
        },
        [800, 800],
    )
    .unwrap()
    .view_projection()
}

#[test]
fn bounded_depth_keeps_off_center_planar_aperture_local_without_changing_full_depth_api() {
    let vp = camera(true);
    let model_bounds = [[0., 0., 0.], [1., 1., 0.]];
    let depth = model_depth_range(vp, Mat4::IDENTITY, model_bounds).unwrap();
    let center = vp * Vec4::new(0.5, 0.5, 0., 1.);
    let xy = [
        [
            f64::from(center.x / center.w) - 0.01875,
            f64::from(center.y / center.w) - 0.01875,
        ],
        [
            f64::from(center.x / center.w) + 0.01875,
            f64::from(center.y / center.w) + 0.01875,
        ],
    ];
    let full = bounds(vp, xy).unwrap();
    assert_eq!(full, bounds_with_depth(vp, xy, [0., 1.]).unwrap());
    let local = bounds_with_depth(vp, xy, depth).unwrap();
    // 手算：z=0、眼z10、fov60，6*DPI1.25/800像素半宽对应0.108254世界单位。
    for axis in 0..2 {
        assert!(local[0][axis] < 0.5 && local[1][axis] > 0.5);
        assert!(local[1][axis] - local[0][axis] < 0.25);
        assert!(full[1][axis] - full[0][axis] > 2.);
    }
}

#[test]
fn model_depth_contains_same_f32_two_stage_projection_interior_for_affine_and_mirrored_sources() {
    let models = [
        Mat4::IDENTITY,
        crate::canvas_scene::instance_transform([0.75, 0., 0.], [0.; 3], [-1.5, 0.75, 1.25]),
        crate::canvas_scene::instance_transform([0.5, -0.5, 1.], [15., 20., 25.], [2., 0.5, 1.25]),
    ];
    for perspective in [false, true] {
        let vp = camera(perspective);
        for model in models {
            let domain = [[0., 0., -0.5], [1., 1., 0.5]];
            let depth = model_depth_range(vp, model, domain).unwrap();
            let matrix = vp * model;
            let mut covered = 0;
            for x in [0., 0.25, 0.5, 0.75, 1.] {
                for y in [0., 0.25, 0.5, 0.75, 1.] {
                    for z in [-0.5, 0., 0.5] {
                        let clip = vp * (model * Vec4::new(x, y, z, 1.));
                        let ndc = (clip / clip.w).to_array();
                        assert!(depth[0] <= f64::from(ndc[2]) && depth[1] >= f64::from(ndc[2]));
                        let xy = [
                            [f64::from(ndc[0]) - 0.02, f64::from(ndc[1]) - 0.02],
                            [f64::from(ndc[0]) + 0.02, f64::from(ndc[1]) + 0.02],
                        ];
                        let local = bounds_with_depth(matrix, xy, depth).unwrap();
                        for (i, value) in [x, y, z].into_iter().enumerate() {
                            assert!(
                                local[0][i] <= f64::from(value) && local[1][i] >= f64::from(value)
                            );
                        }
                        covered += 1;
                    }
                }
            }
            assert_eq!(covered, 75, "非空内部覆盖，不能只取八角当独立oracle");
        }
    }
}

#[test]
fn rational_nonconstant_w_depth_uses_all_corners_and_outward_boundary() {
    // z'=1/2，w'=1+x/2；在[-1,1]上深度严格覆盖[1/3,1]。
    let vp = Mat4::from_cols(
        Vec4::new(1., 0., 0., 0.5),
        Vec4::new(0., 1., 0., 0.),
        Vec4::new(0., 0., 1., 0.),
        Vec4::new(0., 0., 0.5, 1.),
    );
    let depth = model_depth_range(vp, Mat4::IDENTITY, [[-1., -1., 0.], [1., 1., 0.]]).unwrap();
    assert!(depth[0] < 1. / 3. && depth[1] == 1.);
    assert!(depth[0] > 0.3, "可以收紧，但不能舍入到真下界之内");
}

#[test]
fn near_eye_invalid_overflow_and_fully_clipped_domains_keep_unknown_instead_of_empty_box() {
    let vp = camera(true);
    for domain in [
        [[-1., -1., 9.], [1., 1., 11.]],  // 跨眼平面。
        [[-1., -1., 11.], [1., 1., 12.]], // 完全在眼后。
        [[-1., -1., 10.], [1., 1., 10.]],
        [[0., 0., 0.], [f32::NAN, 1., 0.]],
        [[1., 0., 0.], [0., 1., 0.]],
    ] {
        assert!(model_depth_range(vp, Mat4::IDENTITY, domain).is_none());
        let old = bounds(vp, [[-0.1; 2], [0.1; 2]]);
        let fallback = bounds_with_depth(vp, [[-0.1; 2], [0.1; 2]], [0., 1.]);
        assert_eq!(old, fallback);
    }
    let huge = Mat4::from_cols(Vec4::new(f32::MAX, 0., 0., 0.), Vec4::Y, Vec4::Z, Vec4::W);
    assert!(model_depth_range(vp, huge, [[0.; 3], [2.; 3]]).is_none());
    assert!(bounds_with_depth(vp, [[-0.1; 2], [0.1; 2]], [0.5, 0.25]).is_none());
    assert!(bounds_with_depth(vp, [[-0.1; 2], [0.1; 2]], [0., f64::NAN]).is_none());
}

#[test]
fn stored_f32_depth_encloses_independent_fraction_corner_and_interior_oracle() {
    let decode = |text: &str| {
        text.split(',')
            .map(|v| f32::from_bits(u32::from_str_radix(v, 16).unwrap()))
            .collect::<Vec<_>>()
    };
    let matrix = |text: &str| {
        let v = decode(text);
        assert_eq!(v.len(), 16);
        Mat4::from_cols(
            Vec4::new(v[0], v[1], v[2], v[3]),
            Vec4::new(v[4], v[5], v[6], v[7]),
            Vec4::new(v[8], v[9], v[10], v[11]),
            Vec4::new(v[12], v[13], v[14], v[15]),
        )
    };
    let mut count = 0;
    for line in include_str!("depth-oracle.tsv").lines() {
        let row = line.split('\t').collect::<Vec<_>>();
        assert_eq!(row.len(), 6);
        let v = decode(row[3]);
        assert_eq!(v.len(), 6);
        let range = model_depth_range(
            matrix(row[1]),
            matrix(row[2]),
            [[v[0], v[1], v[2]], [v[3], v[4], v[5]]],
        )
        .unwrap();
        let expected = [row[4].parse::<f64>().unwrap(), row[5].parse().unwrap()];
        assert!(
            range[0] <= expected[0] && range[1] >= expected[1],
            "{}",
            row[0]
        );
        count += 1;
    }
    assert_eq!(count, 12, "固定独立真值不能空集过测");
}

#[test]
fn exact_maximum_absolute_sum_does_not_certify_nonoverflowing_f32_accumulation() {
    let a = f32::from_bits(0x7f7ffffd); // MAX-2*2^104。
    let b = 0.75 * 2f32.powi(104);
    let d = 0.5 * 2f32.powi(104);
    assert_eq!(
        f64::from(a) + 2. * f64::from(b) + f64::from(d),
        f64::from(f32::MAX)
    );
    assert!((((a + b) + b) + d).is_infinite());
    let accumulated = Mat4::from_cols(
        Vec4::new(a, 0., 0., 0.),
        Vec4::new(b, 1., 0., 0.),
        Vec4::new(b, 0., 0.5, 0.),
        Vec4::new(d, 0., 0., 1.),
    );
    let small = Mat4::from_cols(
        Vec4::new(f32::MIN_POSITIVE, 0., 0., 0.),
        Vec4::Y,
        Vec4::Z,
        Vec4::W,
    );
    assert!(
        model_depth_range(small, accumulated, [[1.; 3]; 2]).is_none(),
        "M*p阶段必须保守退回原全深度"
    );
    assert!(
        model_depth_range(accumulated, Mat4::IDENTITY, [[1.; 3]; 2]).is_none(),
        "VP*world阶段同样留裕量"
    );
    assert!(model_depth_range(camera(true), Mat4::IDENTITY, [[0.; 3], [1., 1., 0.]]).is_some());
}
