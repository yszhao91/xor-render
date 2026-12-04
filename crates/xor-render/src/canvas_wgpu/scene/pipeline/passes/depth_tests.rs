//! 直接核生产PSO深度描述；相机域变更不能波及独立标准Shadow域。
use super::{CAMERA_DEPTH_CLEAR, camera_depth_state, shadow_depth_state};

#[test]
fn reverse_camera_and_standard_shadow_depth_domains_are_independent() {
    assert_eq!(CAMERA_DEPTH_CLEAR, 0.0);
    for write in [true, false] {
        let camera = camera_depth_state(write);
        assert_eq!(camera.format, wgpu::TextureFormat::Depth32Float);
        assert_eq!(camera.depth_write_enabled, Some(write));
        assert_eq!(
            camera.depth_compare,
            Some(wgpu::CompareFunction::GreaterEqual)
        );
        // LineList沿同状态只测试；任何constant/slope偏移都违反其真实WebGPU限制。
        assert_eq!(camera.bias.constant, 0);
        assert_eq!(camera.bias.slope_scale, 0.0);
        assert_eq!(camera.bias.clamp, 0.0);
    }
    let single = shadow_depth_state(false, 3);
    assert_eq!(single.depth_write_enabled, Some(true));
    assert_eq!(single.depth_compare, Some(wgpu::CompareFunction::LessEqual));
    assert_eq!(single.bias.constant, 3);
    assert_eq!(single.bias.slope_scale, 2.0);
    assert_eq!(single.bias.clamp, 0.0);
    let cascades = shadow_depth_state(true, 3);
    assert_eq!(cascades.depth_write_enabled, Some(true));
    assert_eq!(
        cascades.depth_compare,
        Some(wgpu::CompareFunction::LessEqual)
    );
    assert_eq!(cascades.bias.constant, 0);
    assert_eq!(cascades.bias.slope_scale, 0.0);
    assert_eq!(cascades.bias.clamp, 0.0);
}
