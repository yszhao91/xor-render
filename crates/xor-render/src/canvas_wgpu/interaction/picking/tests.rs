use super::*;

#[test]
fn center_pointer_picks_visible_cube_before_ground() {
    let camera = OrbitCamera::default();
    let ray = camera.ray([0.5, 0.5], 16.0 / 9.0);
    let scene = CanvasSceneSnapshot {
        objects: vec![
            object("cube", CanvasSceneShape::Cube, [0.0, 0.9, 0.0]),
            object("ground", CanvasSceneShape::Plane, [0.0, 0.0, 0.0]),
        ],
        ..Default::default()
    };
    assert_eq!(
        pick_object(camera, &scene, &ray, [0.5, 0.5], 16.0 / 9.0).map(|value| value.id.as_str()),
        Some("cube")
    );
}

#[test]
fn sketch_control_point_has_priority_over_curve_bounds() {
    let camera = OrbitCamera::default();
    let aspect = 16.0 / 9.0;
    let point_position = [0.0, 0.9, 0.0];
    let pointer = camera
        .project(vec3(point_position), aspect)
        .expect("控制点应位于相机前方");
    let ray = camera.ray(pointer, aspect);
    let mut curve = object(
        "sketch/s1/arc1@edge",
        CanvasSceneShape::Sphere,
        point_position,
    );
    curve.scale = [4.0; 3];
    curve.pick_path = vec![[-1.0, 0.9, 0.0], [1.0, 0.9, 0.0]];
    let mut point = object(
        "sketch/s1/arc1@start",
        CanvasSceneShape::Sphere,
        point_position,
    );
    point.scale = [0.065; 3];
    let scene = CanvasSceneSnapshot {
        objects: vec![curve, point],
        ..Default::default()
    };

    assert_eq!(
        pick_object(camera, &scene, &ray, pointer, aspect).map(|value| value.id.as_str()),
        Some("sketch/s1/arc1@start")
    );
}

#[test]
fn sketch_curve_only_hits_near_its_visible_stroke() {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0, 0.0, 10.0],
        rotation_degrees: [0.0; 3],
        target: Some([0.0, 0.0, 0.0]),
        up: Some([0.0, 1.0, 0.0]),
        projection: crate::canvas_scene::CanvasProjection::Orthographic {
            vertical_size: 4.0,
            near: 0.01,
            far: 100.0,
        },
    });
    let mut curve = object("sketch/s1/arc1@edge", CanvasSceneShape::Sphere, [0.0; 3]);
    curve.scale = [2.0; 3];
    curve.pick_path = vec![[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let scene = CanvasSceneSnapshot {
        objects: vec![curve],
        ..Default::default()
    };
    let pointer = camera.project(Vec3::ZERO, 1.0).expect("中心应可投影");
    let ray = camera.ray(pointer, 1.0);

    assert!(pick_object(camera, &scene, &ray, pointer, 1.0).is_none());
}

#[test]
fn curve_world_tolerance_changes_with_orthographic_zoom() {
    let mut curve = object("sketch/s1/line1@edge", CanvasSceneShape::Cube, [0.0; 3]);
    curve.pick_path = vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let scene = CanvasSceneSnapshot {
        objects: vec![curve],
        ..Default::default()
    };
    let mut camera = OrbitCamera::default();
    let configure = |camera: &mut OrbitCamera, vertical_size| {
        camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [0.0, 0.0, 10.0],
            rotation_degrees: [0.0; 3],
            target: Some([0.0, 0.0, 0.0]),
            up: Some([0.0, 1.0, 0.0]),
            projection: crate::canvas_scene::CanvasProjection::Orthographic {
                vertical_size,
                near: 0.01,
                far: 100.0,
            },
        });
    };
    configure(&mut camera, 4.0);
    let pointer = camera
        .project(Vec3::new(0.0, 0.1, 0.0), 1.0)
        .expect("测试点应可投影");
    let ray = camera.ray(pointer, 1.0);
    assert!(pick_object(camera, &scene, &ray, pointer, 1.0).is_none());

    configure(&mut camera, 40.0);
    let pointer = camera
        .project(Vec3::new(0.0, 0.1, 0.0), 1.0)
        .expect("测试点应可投影");
    let ray = camera.ray(pointer, 1.0);
    assert_eq!(
        pick_object(camera, &scene, &ray, pointer, 1.0).map(|object| object.id.as_str()),
        Some("sketch/s1/line1@edge")
    );
}

#[test]
fn sphere_intersection_rejects_ray_pointing_away() {
    let ray = Ray::new(Vec3::ZERO, Vec3::NEG_Z);
    assert_eq!(
        intersect_object(
            &ray,
            &object("sphere", CanvasSceneShape::Sphere, [0.0, 0.0, 5.0])
        ),
        None
    );
}

#[test]
fn semantic_target_uses_a_surface_point_instead_of_a_hole_center() {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
        position: [0.0, 0.0, 10.0],
        rotation_degrees: [0.0; 3],
        target: Some([0.0, 0.0, 0.0]),
        up: Some([0.0, 1.0, 0.0]),
        projection: crate::canvas_scene::CanvasProjection::Orthographic {
            vertical_size: 6.0,
            near: 0.01,
            far: 100.0,
        },
    });
    let mut ring = object("feature/ring", CanvasSceneShape::Cube, [0.0; 3]);
    ring.pick_triangles =
        std::sync::Arc::new(vec![[[1.0, -1.0, 0.0], [2.0, -1.0, 0.0], [1.0, 1.0, 0.0]]]);
    let scene = CanvasSceneSnapshot {
        objects: vec![ring],
        ..Default::default()
    };

    let pointer = semantic_target_position(camera, &scene, "feature/ring", 1.0)
        .expect("带孔实体应提供真实表面点击点");
    assert!(pointer[0] > 0.5, "点击点不应退化到孔洞中心");
    let ray = camera.ray(pointer, 1.0);
    assert_eq!(
        pick_object(camera, &scene, &ray, pointer, 1.0).map(|object| object.id.as_str()),
        Some("feature/ring")
    );
}

fn object(id: &str, shape: CanvasSceneShape, position: [f32; 3]) -> CanvasSceneObject {
    let mut object = CanvasSceneObject::new(id, shape);
    object.position = position;
    object
}
