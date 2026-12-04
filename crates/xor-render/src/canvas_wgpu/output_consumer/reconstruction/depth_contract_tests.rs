//! 旧Standard与新Reverse输出各自用编码时逆矩阵；不读当前renderer约定。
use super::*;

#[test]
fn reverse_z_saved_outputs_preserve_both_depth_domains_and_covered_far_zero() {
    let mut standard = super::tests::metadata();
    // 手写near1/far9的正交逆投影，眼空间沿-Z；独立于生产投影构造。
    standard.inverse_view_projection[10] = -8.0;
    standard.inverse_view_projection[14] = -1.0;
    let mut reverse = standard.clone();
    reverse.depth_convention = CanvasDepthConvention::ReverseZeroToOne;
    reverse.inverse_view_projection[10] = 8.0;
    reverse.inverse_view_projection[14] = -9.0;
    for (standard_depth, reverse_depth, eye_distance) in
        [(0.0, 1.0, 1.0), (0.375, 0.625, 4.0), (1.0, 0.0, 9.0)]
    {
        let a = standard
            .reconstruct_world_position([11, 20], standard_depth)
            .unwrap();
        let b = reverse
            .reconstruct_world_position([11, 20], reverse_depth)
            .unwrap();
        assert_eq!(a, b);
        assert_eq!(b[2], reverse.world_frame.origin()[2] - eye_distance);
    }
    // 只篡改inverse而沿旧depth输入，反事实结果应不同：不得给Reverse再做1-depth。
    assert_ne!(
        reverse.reconstruct_world_position([11, 20], 0.375).unwrap(),
        standard
            .reconstruct_world_position([11, 20], 0.375)
            .unwrap()
    );
}
