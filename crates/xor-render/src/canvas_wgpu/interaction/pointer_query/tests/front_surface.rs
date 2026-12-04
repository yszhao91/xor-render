//! 原Surface遍历的独立几何/深度oracle；普通选择政策保持不变。
use super::*;
#[test]
fn readonly_nearest_surface_blocks_back_owner_without_changing_normal_selection() {
    let camera = camera(40.);
    for reverse in [false, true] {
        let mut front = sphere(5.);
        front.selectable = false;
        let mut objects = vec![mesh(0.), front];
        if reverse {
            objects.reverse();
        }
        let scene = CanvasSceneSnapshot {
            objects,
            ..Default::default()
        };
        let legacy = pointer_target(camera, &scene, [0.5, 0.5], 1.);
        assert_eq!(legacy.picked_object_id.as_deref(), Some("mesh"));
        assert!(legacy.pointer_surface_blocked_reason.is_none());
        let front = front_surface_target(camera, &scene, [0.5, 0.5], 1.);
        assert_eq!(front.picked_object_id.as_deref(), Some("sphere"));
        assert!(front.pointer_surface_blocked_reason.is_some());
        assert!((front.picked_world_position.unwrap()[2] - 6.).abs() < 1e-5);
        assert!(!front.selection_requested);
    }
}
#[test]
fn surface_query_does_not_use_control_priority_or_nonrendered_proxy_depth() {
    let camera = camera(40.);
    let mut point = CanvasSceneObject::new("draft@start", CanvasSceneShape::Sphere);
    point.pick_path = vec![[0., 0., -2.]];
    point.renderable = false;
    let scene = CanvasSceneSnapshot {
        objects: vec![mesh(0.), point],
        ..Default::default()
    };
    assert_eq!(
        pointer_target(camera, &scene, [0.5, 0.5], 1.)
            .picked_object_id
            .as_deref(),
        Some("draft@start")
    );
    let front = front_surface_target(camera, &scene, [0.5, 0.5], 1.);
    assert_eq!(front.picked_object_id.as_deref(), Some("mesh"));
    assert_eq!(front.picked_world_position, Some([0., 0., 0.]));
    assert!(front.pointer_surface_blocked_reason.is_none());
}
#[test]
fn unknown_visible_native_geometry_refuses_coverage_instead_of_fake_cube_and_hidden_does_not_block()
{
    let camera = camera(40.);
    let mut native = CanvasSceneObject::new("wire-only", CanvasSceneShape::Cube);
    native.mesh_asset = Some("native-lines".into());
    native.position = [0., 0., 5.];
    let mut scene = CanvasSceneSnapshot {
        objects: vec![mesh(0.), native],
        ..Default::default()
    };
    let blocked = front_surface_target(camera, &scene, [0.5, 0.5], 1.);
    assert_eq!(blocked.picked_object_id.as_deref(), Some("wire-only"));
    assert!(blocked.pointer_surface_blocked_reason.is_some());
    assert_eq!(blocked.picked_world_position, None);
    scene.objects[1].visible = false;
    let read = front_surface_target(camera, &scene, [0.5, 0.5], 1.);
    assert_eq!(read.picked_object_id.as_deref(), Some("mesh"));
    assert!(read.pointer_surface_blocked_reason.is_none());
    scene.objects[1].visible = true;
    scene.objects[1].layers = CanvasLayerMask::from_bits(0x80000000);
    let mut source = camera.scene_camera();
    source.cull_mask = CanvasLayerMask::from_bits(1);
    scene.camera = Some(source);
    assert_eq!(
        front_surface_target(camera, &scene, [0.5, 0.5], 1.)
            .picked_object_id
            .as_deref(),
        Some("mesh")
    );
}
#[test]
fn front_surface_uses_real_hole_triangles_ray_clip_and_mirrored_instance() {
    let mut hole = mesh(5.);
    hole.id = "hole".into();
    hole.selectable = false;
    // 两条实际三角面位于x两侧，中心射线穿过真实孔；不以AABB充当面。
    hole.pick_triangles = vec![
        [[-2., -2., 0.], [-0.5, -2., 0.], [-0.5, 2., 0.]],
        [[0.5, -2., 0.], [2., -2., 0.], [0.5, 2., 0.]],
    ]
    .into();
    hole.scale = [-2., 1., 0.5];
    let scene = CanvasSceneSnapshot {
        objects: vec![hole, mesh(0.)],
        ..Default::default()
    };
    let read = front_surface_target(camera(40.), &scene, [0.5, 0.5], 1.);
    assert_eq!(read.picked_object_id.as_deref(), Some("mesh"));
    assert!(read.pointer_surface_blocked_reason.is_none());
    let clipped = front_surface_target(camera(6.), &scene, [0.5, 0.5], 1.);
    assert!(clipped.picked_object_id.is_none() && clipped.pointer_surface_blocked_reason.is_none());
}

#[test]
fn front_surface_world_point_does_not_use_control_name_semantics() {
    // 相机中心射线沿-z，单位球心z=5；前表面严格z=6，语义控点仍是球心。
    for suffix in ["start", "end", "center", "whole"] {
        let id = format!("front@{suffix}");
        let mut front = sphere(5.);
        front.id = id.clone();
        let scene = CanvasSceneSnapshot {
            objects: vec![front],
            ..Default::default()
        };
        let legacy = pointer_target(camera(40.), &scene, [0.5, 0.5], 1.);
        assert_eq!(legacy.picked_object_id.as_deref(), Some(id.as_str()));
        assert_eq!(legacy.picked_world_position, Some([0., 0., 5.]));
        assert!(legacy.pointer_surface_blocked_reason.is_none());
        let surface = front_surface_target(camera(40.), &scene, [0.5, 0.5], 1.);
        assert_eq!(surface.picked_object_id.as_deref(), Some(id.as_str()));
        let point = surface.picked_world_position.unwrap();
        assert_eq!([point[0], point[1]], [0., 0.]);
        assert!((point[2] - 6.).abs() < 1e-5);
        assert!(surface.pointer_surface_blocked_reason.is_none());
        assert!(!surface.selection_requested);
    }
}
