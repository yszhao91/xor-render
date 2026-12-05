//! 独立解析射线公式；不调用生产ray作为期望、不靠实际GPU替代数学合同。
use super::*;
use crate::{
    canvas::PhysicalCanvasRect,
    canvas_scene::{CanvasProjection, CanvasSceneCamera},
};
use rcmg_game::Vec4;

fn direction(camera: ViewCamera, ndc: [f32; 2]) -> Vec3 {
    let inverse = camera.sky_inverse_ray_projection();
    let near = inverse * Vec4::new(ndc[0], ndc[1], 1.0, 1.0);
    let far = inverse * Vec4::new(ndc[0], ndc[1], 0.0, 1.0);
    (far.truncate() * near.w - near.truncate() * far.w).normalize()
}

#[test]
fn sky_rays_follow_author_rotation_crop_and_orthographic_forward_without_translation() {
    let source = CanvasSceneCamera {
        position: [0.0; 3],
        target: Some([1.0, 0.0, 0.0]),
        up: Some([0.0, 1.0, 0.0]),
        projection: CanvasProjection::Perspective {
            vertical_fov_degrees: 60.0,
            near: 0.1,
            far: 100.0,
        },
        rotation_degrees: [0.0; 3],
        cull_mask: crate::canvas_scene::CanvasLayerMask::ALL,
    };
    let original = ViewCamera::from_scene(source, [100, 50]).unwrap();
    let distant = ViewCamera::from_scene(
        CanvasSceneCamera {
            projection: CanvasProjection::Perspective {
                vertical_fov_degrees: 60.0,
                near: 1.0,
                far: 1_000_000.0,
            },
            ..source
        },
        [100, 50],
    )
    .unwrap();
    let shifted = ViewCamera::from_scene(
        CanvasSceneCamera {
            position: [4096.0, -1024.0, 8192.0],
            target: Some([4097.0, -1024.0, 8192.0]),
            ..source
        },
        [100, 50],
    )
    .unwrap();
    assert_eq!(
        original.sky_inverse_ray_projection(),
        shifted.sky_inverse_ray_projection()
    );
    for ndc in [[0.0, 0.0], [-0.7, 0.6], [0.9, -0.8]] {
        // forward=+X、right=+Z、up=+Y；透视相似三角形不依赖near/far。
        let tan = (60.0_f64.to_radians() / 2.0).tan();
        let expected = Vec3::new(
            1.0,
            (f64::from(ndc[1]) * tan) as f32,
            (f64::from(ndc[0]) * 2.0 * tan) as f32,
        )
        .normalize();
        assert!((direction(original, ndc) - expected).length() < 2.0e-5);
        assert!((direction(distant, ndc) - expected).length() < 2.0e-5);
    }
    // 仅数学极限仪表；作者入口仍保留有限射线预检，不宣称开放无限far作者值。
    let mut limit = original;
    let focal = 1.0 / (60.0_f32.to_radians() * 0.5).tan();
    // 独立有限矩阵表达无限远极限，不依赖数学库尚未提供的便捷函数。
    limit.projection = Mat4::from_cols(
        Vec4::new(focal / 2.0, 0.0, 0.0, 0.0),
        Vec4::new(0.0, focal, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 0.0, -1.0),
        Vec4::new(0.0, 0.0, 0.1, 0.0),
    );
    let far = limit.sky_inverse_ray_projection() * Vec4::new(0.0, 0.0, 0.0, 1.0);
    assert_eq!(far.w, 0.0);
    assert!((direction(limit, [0.0, 0.0]) - Vec3::X).length() < 2.0e-5);
    let clipped = original
        .cropped(
            PhysicalCanvasRect::new(0, 0, 100, 50),
            PhysicalCanvasRect::new(20, 5, 60, 30),
        )
        .unwrap();
    for (new, old) in [
        ([0.0, 0.0], [0.0, 0.2]),
        ([-1.0, -1.0], [-0.6, -0.4]),
        ([1.0, 1.0], [0.6, 0.8]),
    ] {
        assert!((direction(clipped, new) - direction(original, old)).length() < 2.0e-5);
    }
    let orthographic = ViewCamera::from_scene(
        CanvasSceneCamera {
            projection: CanvasProjection::Orthographic {
                vertical_size: 6.0,
                near: 0.1,
                far: 100.0,
            },
            ..source
        },
        [100, 50],
    )
    .unwrap();
    for ndc in [[0.0, 0.0], [-1.0, 1.0], [1.0, -1.0]] {
        assert!((direction(orthographic, ndc) - Vec3::X).length() < 2.0e-5);
    }
}
