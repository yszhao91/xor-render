//! 原模拟秒和严格作者相机直接进入同一块Uniform，不从VP或墙钟重建前向。
use super::*;
use crate::{
    canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneCamera},
    canvas_wgpu::views::ViewCamera,
};

#[test]
fn shader_frame_keeps_host_seconds_and_projection_independent_camera_forward() {
    for projection in [
        CanvasProjection::Perspective {
            vertical_fov_degrees: 50.0,
            near: 0.1,
            far: 100.0,
        },
        CanvasProjection::Orthographic {
            vertical_size: 5.0,
            near: 0.1,
            far: 100.0,
        },
    ] {
        let camera = ViewCamera::from_scene(
            CanvasSceneCamera {
                position: [4.0, 5.0, 6.0],
                target: Some([7.0, 9.0, 6.0]),
                up: Some([0.0, 0.0, 1.0]),
                rotation_degrees: [0.0; 3],
                cull_mask: CanvasLayerMask::ALL,
                projection,
            },
            [128, 96],
        )
        .unwrap();
        for seconds in [0.0, 0.25, 1.0, 65_536.125] {
            let frame = shader_frame(camera, seconds);
            assert_eq!(frame[0].to_bits(), (seconds as f32).to_bits());
            for (actual, expected) in frame[1..].iter().zip([0.6, 0.8, 0.0]) {
                assert!((actual - expected).abs() < 1.0e-6);
            }
            let eye = camera.eye();
            assert_eq!([eye.x, eye.y, eye.z], [4.0, 5.0, 6.0]);
        }
    }
}
