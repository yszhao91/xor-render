//! 规范给定的齐次裁剪边界；独立常量，不从待测矩阵反推期望。
use super::clip_to_viewport;
use rcmg_game::Vec4;

#[test]
fn viewport_projection_respects_finite_homogeneous_depth_and_positive_w() {
    for depth in [0., 0.5, 1.] {
        assert_eq!(
            clip_to_viewport(Vec4::new(0., 0., depth, 1.)),
            Some([0.5; 2])
        );
    }
    for clip in [
        Vec4::new(0., 0., -f32::from_bits(1), 1.),
        Vec4::new(0., 0., 1.0_f32.next_up(), 1.),
        Vec4::new(0., 0., 0., 0.),
        Vec4::new(0., 0., 0., -0.),
        Vec4::new(0., 0., -0.5, -1.),
    ] {
        assert_eq!(clip_to_viewport(clip), None, "{clip:?}");
    }
    for at in 0..4 {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut clip = [0., 0., 0.5, 1.];
            clip[at] = invalid;
            assert_eq!(
                clip_to_viewport(Vec4::new(clip[0], clip[1], clip[2], clip[3])),
                None
            );
        }
    }
}

#[test]
fn viewport_projection_preserves_xy_offscreen_contract_without_w_epsilon() {
    assert_eq!(
        clip_to_viewport(Vec4::new(3., -3., 0.5, 1.)),
        Some([2., 2.])
    );
    let w = f32::from_bits(1);
    assert_eq!(clip_to_viewport(Vec4::new(0., 0., 0., w)), Some([0.5; 2]));
    assert_eq!(clip_to_viewport(Vec4::new(f32::MAX, 0., 0., w)), None);
}
