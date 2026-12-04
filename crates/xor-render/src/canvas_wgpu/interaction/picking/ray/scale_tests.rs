//! 可见平面不受法向轴缩放影响；手算世界ray参数，不调用被测变换生成oracle。
use super::*;

fn triangle() -> [[f32; 3]; 3] {
    [[0.; 3], [1., 0., 0.], [0., 1., 0.]]
}
#[test]
fn same_visible_plane_keeps_world_parameter_when_only_normal_trs_axis_changes() {
    let ray = Ray {
        origin: Vec3::new(0.25, 0.25, 10.),
        direction: Vec3::new(0., 0., -2.),
    };
    for scale in [
        2_f32.powi(-20),
        1.,
        2_f32.powi(20),
        2_f32.powi(28),
        -2_f32.powi(28),
    ] {
        let mut object = CanvasSceneObject::new("plane-scale", CanvasSceneShape::Plane);
        object.scale = [1., 1., scale];
        object.pick_triangles = vec![triangle()].into();
        // 所有三角顶点z=0，改变scale.z后实际可见三角逐位相同。
        assert_eq!(intersect_pick_triangles(&ray, &object), Some(5.));
    }
}
#[test]
fn tiny_or_near_valid_surface_is_not_rejected_by_anonymous_area_or_distance_epsilon() {
    let side = 2_f32.powi(-14);
    let mut object = CanvasSceneObject::new("tiny", CanvasSceneShape::Plane);
    object.pick_triangles = vec![[[0.; 3], [side, 0., 0.], [0., side, 0.]]].into();
    let ray = Ray {
        origin: Vec3::new(side / 4., side / 4., 1.),
        direction: Vec3::NEG_Z,
    };
    assert_eq!(intersect_pick_triangles(&ray, &object), Some(1.));
    object.pick_triangles = vec![triangle()].into();
    let ray = Ray {
        origin: Vec3::new(0.25, 0.25, 2_f32.powi(-24)),
        direction: Vec3::NEG_Z,
    };
    assert_eq!(
        intersect_pick_triangles(&ray, &object),
        Some(2_f32.powi(-24))
    );
}
#[test]
fn public_triangle_adapter_keeps_outside_degenerate_away_and_invalid_rays_rejected() {
    let mut object = CanvasSceneObject::new("negative", CanvasSceneShape::Plane);
    object.pick_triangles = vec![triangle()].into();
    for ray in [
        Ray {
            origin: Vec3::new(0.75, 0.75, 1.),
            direction: Vec3::NEG_Z,
        },
        Ray {
            origin: Vec3::new(0.25, 0.25, 1.),
            direction: Vec3::Z,
        },
        Ray {
            origin: Vec3::new(0.25, 0.25, 1.),
            direction: Vec3::ZERO,
        },
        Ray {
            origin: Vec3::new(f32::NAN, 0.25, 1.),
            direction: Vec3::NEG_Z,
        },
    ] {
        assert!(intersect_pick_triangles(&ray, &object).is_none());
    }
    object.pick_triangles = vec![[[0.; 3]; 3]].into();
    assert!(intersect_pick_triangles(
        &Ray {
            origin: Vec3::Z,
            direction: Vec3::NEG_Z
        },
        &object
    )
    .is_none());
}

#[test]
fn normal_world_size_keeps_hit_when_source_and_trs_exceed_determinant_range() {
    // 只验CPU三角适配；GPU SceneInstance的既有normal范围准入另行管理。
    let ray = Ray {
        origin: Vec3::new(0., 0., 10.),
        direction: Vec3::new(0., 0., -2.),
    };
    for exponent in [-54, 54] {
        let scale = 2_f32.powi(exponent);
        let extent = 2_f32.powi(-exponent);
        assert_eq!(scale * extent, 1., "世界三角半宽始终为一个场景单位");
        for mirror in [1., -1.] {
            let mut object = CanvasSceneObject::new("normal-world-size", CanvasSceneShape::Plane);
            object.scale = [mirror * scale, scale, scale];
            object.pick_triangles = vec![[
                [-extent, -extent, 0.],
                [extent, -extent, 0.],
                [0., extent, 0.],
            ]]
            .into();
            assert_eq!(
                intersect_pick_triangles(&ray, &object),
                Some(5.),
                "exponent={exponent}, mirror={mirror}"
            );
        }
    }
}

#[test]
fn unrepresentable_or_singular_local_ray_is_explicitly_outside_numeric_adapter() {
    let ray = Ray {
        origin: Vec3::new(0., 0., 10.),
        direction: Vec3::NEG_Z,
    };
    for scale in [[0.; 3], [f32::from_bits(1); 3], [f32::NAN; 3]] {
        let mut object = CanvasSceneObject::new("invalid-trs", CanvasSceneShape::Plane);
        object.scale = scale;
        // 与“已覆盖但未相交”分开验证：根本不能形成合法的局部射线。
        assert!(super::super::triangle_ray::TriangleRay::new(&ray, &object).is_none());
    }
}
