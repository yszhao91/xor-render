//! 同一个只读查询和普通选择消费者验证遮挡/mask/裁剪，不冒充GPU验收。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasProjection, CanvasSceneObject, CanvasSceneShape};
use xor_math::Vec3;

fn camera(far: f32) -> OrbitCamera {
    let mut camera = OrbitCamera::default();
    camera.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
        cull_mask: CanvasLayerMask::default_camera(),
        position: [0., 0., 10.],
        rotation_degrees: [0.; 3],
        target: Some([0.; 3]),
        up: Some([0., 1., 0.]),
        projection: CanvasProjection::Orthographic {
            vertical_size: 8.,
            near: 1.,
            far,
        },
    });
    camera
}
fn sphere(z: f32) -> CanvasSceneObject {
    let mut object = CanvasSceneObject::new("sphere", CanvasSceneShape::Sphere);
    object.position[2] = z;
    object
}
fn mesh(z: f32) -> CanvasSceneObject {
    let mut object = CanvasSceneObject::new("mesh", CanvasSceneShape::Cube);
    object.position[2] = z;
    object.pick_triangles = vec![[[-2., -2., 0.], [2., -2., 0.], [0., 2., 0.]]].into();
    object
}
fn ordinary(
    camera: OrbitCamera,
    scene: &CanvasSceneSnapshot,
    pointer: [f32; 2],
) -> CanvasInputOutcome {
    let mut camera = camera;
    SceneInteractionController::default().handle_inputs(
        &mut camera,
        scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::Navigate,
        &[CanvasPointerInput {
            phase: CanvasPointerPhase::Click,
            button: Some(CanvasPointerButton::Left),
            normalized_x: pointer[0],
            normalized_y: pointer[1],
            delta_x: 0.,
            delta_y: 0.,
            modifiers: Default::default(),
        }],
        1.,
    )
}
#[test]
fn nearest_primitive_and_triangle_compare_in_one_order_for_query_and_normal_selection() {
    let camera = camera(40.);
    for (sphere_z, mesh_z, expected) in [(5., 0., "sphere"), (0., 5., "mesh")] {
        for reverse in [false, true] {
            let mut objects = vec![sphere(sphere_z), mesh(mesh_z)];
            if reverse {
                objects.reverse();
            }
            let scene = CanvasSceneSnapshot {
                objects,
                ..Default::default()
            };
            let read = pointer_target(camera, &scene, [0.5, 0.5], 1.);
            assert_eq!(read.picked_object_id.as_deref(), Some(expected));
            assert!(!read.selection_requested);
            assert_eq!(
                ordinary(camera, &scene, [0.5, 0.5]).picked_object_id,
                read.picked_object_id
            );
        }
    }
}
#[test]
fn current_mask_and_hidden_front_object_do_not_block_visible_back_mesh() {
    let camera = camera(40.);
    let mut front = sphere(5.);
    front.layers = CanvasLayerMask::from_bits(0x80000000);
    let mut scene = CanvasSceneSnapshot {
        objects: vec![front, mesh(0.)],
        ..Default::default()
    };
    let mut source = camera.scene_camera();
    source.cull_mask = CanvasLayerMask::from_bits(1);
    scene.camera = Some(source);
    assert_eq!(
        pointer_target(camera, &scene, [0.5, 0.5], 1.)
            .picked_object_id
            .as_deref(),
        Some("mesh")
    );
    scene.camera = None;
    scene.objects[0].visible = false;
    assert_eq!(
        ordinary(camera, &scene, [0.5, 0.5])
            .picked_object_id
            .as_deref(),
        Some("mesh")
    );
}
#[test]
fn far_clip_and_scaled_ellipsoid_distance_use_world_ray_not_normalized_local_distance() {
    let camera = camera(6.);
    let mut front = sphere(5.);
    front.scale = [3., 0.5, 0.25];
    let scene = CanvasSceneSnapshot {
        objects: vec![mesh(0.), front],
        ..Default::default()
    };
    let read = pointer_target(camera, &scene, [0.5, 0.5], 1.);
    assert_eq!(read.picked_object_id.as_deref(), Some("sphere"));
    assert!((read.picked_world_position.unwrap()[2] - 5.25).abs() < 1.0e-4);
    let scene = CanvasSceneSnapshot {
        objects: vec![mesh(0.)],
        ..Default::default()
    };
    assert!(
        pointer_target(camera, &scene, [0.5, 0.5], 1.)
            .picked_object_id
            .is_none()
    );
    assert!(
        ordinary(camera, &scene, [0.5, 0.5])
            .picked_object_id
            .is_none()
    );
}
#[test]
fn rotated_mirrored_plane_is_bounded_and_two_sided_and_cube_does_not_use_a_sphere() {
    let mut plane = CanvasSceneObject::new("plane", CanvasSceneShape::Plane);
    plane.rotation_degrees = [90., 0., 0.];
    plane.scale = [-4., 2., 2.];
    for sign in [-1., 1.] {
        let mut view = camera(40.);
        view.apply_scene_camera(crate::canvas_scene::CanvasSceneCamera {
            cull_mask: CanvasLayerMask::default_camera(),
            position: [0., 0., sign * 5.],
            rotation_degrees: [0.; 3],
            target: Some([0.; 3]),
            up: Some([0., 1., 0.]),
            projection: CanvasProjection::Orthographic {
                vertical_size: 6.,
                near: 0.01,
                far: 40.,
            },
        });
        let scene = CanvasSceneSnapshot {
            objects: vec![plane.clone()],
            ..Default::default()
        };
        for (x, expected) in [(0., true), (2., true), (2.01, false)] {
            let pointer = view.project(Vec3::new(x, 0., 0.), 1.).unwrap();
            assert_eq!(
                pointer_target(view, &scene, pointer, 1.)
                    .picked_object_id
                    .is_some(),
                expected
            );
            assert_eq!(
                ordinary(view, &scene, pointer).picked_object_id.is_some(),
                expected
            );
        }
    }
    let cube = CanvasSceneObject::new("cube", CanvasSceneShape::Cube);
    let view = camera(40.);
    let pointer = view.project(Vec3::new(1.2, 1.2, 0.), 1.).unwrap();
    let scene = CanvasSceneSnapshot {
        objects: vec![cube],
        ..Default::default()
    };
    assert!(
        pointer_target(view, &scene, pointer, 1.)
            .picked_object_id
            .is_none()
    );
    assert!(ordinary(view, &scene, pointer).picked_object_id.is_none());
}

mod front_surface;
mod pixel_context;

mod visual_feedback;

mod reference;
