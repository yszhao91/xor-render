//! 显示反馈不遮挡真实作者；未声明反馈角色的只读表面仍保持前景保护。
use super::*;

#[test]
fn feedback_never_becomes_a_pick_or_surface_blocker_even_with_unknown_mesh() {
    let camera = camera(40.);
    for native in [false, true] {
        for selectable in [false, true] {
            let mut feedback = sphere(5.);
            feedback.id = "display-feedback".into();
            feedback.interaction_role = crate::canvas_scene::CanvasInteractionRole::VisualFeedback;
            feedback.selectable = selectable;
            if native {
                feedback.mesh_asset = Some("actual-lines-without-surface".into());
            }
            let mut scene = CanvasSceneSnapshot {
                objects: vec![feedback, mesh(0.)],
                ..Default::default()
            };
            for reverse in [false, true] {
                if reverse {
                    scene.objects.reverse();
                }
                for result in [
                    pointer_target(camera, &scene, [0.5; 2], 1.),
                    ordinary(camera, &scene, [0.5; 2]),
                    front_surface_target(camera, &scene, [0.5; 2], 1.),
                ] {
                    assert_eq!(result.picked_object_id.as_deref(), Some("mesh"));
                    assert!(result.pointer_surface_blocked_reason.is_none());
                }
            }
        }
    }
}

#[test]
fn readonly_author_surface_remains_blocking_with_feedback_in_front() {
    let camera = camera(40.);
    let mut readonly = sphere(5.);
    readonly.selectable = false;
    let mut feedback = sphere(7.);
    feedback.interaction_role = crate::canvas_scene::CanvasInteractionRole::VisualFeedback;
    let scene = CanvasSceneSnapshot {
        objects: vec![feedback, readonly, mesh(0.)],
        ..Default::default()
    };
    let result = front_surface_target(camera, &scene, [0.5; 2], 1.);
    assert_eq!(result.picked_object_id.as_deref(), Some("sphere"));
    assert!(result.pointer_surface_blocked_reason.is_some());
    assert!((result.picked_world_position.unwrap()[2] - 6.).abs() < 1e-5);
}

#[test]
fn selection_proxy_is_pickable_but_its_decorative_geometry_never_occludes_real_surface() {
    let camera = camera(40.);
    let mut proxy = sphere(5.);
    proxy.id = "topology-edge".into();
    proxy.interaction_role = crate::canvas_scene::CanvasInteractionRole::SelectionProxy;
    proxy.mesh_asset = Some("decorative-tube".into());
    proxy.pick_path = vec![[0., 0., 5.]];
    assert_eq!(
        proxy
            .clone()
            .with_coordinates([0_f64; 3], Vec::new())
            .interaction_role,
        crate::canvas_scene::CanvasInteractionRole::SelectionProxy
    );
    let scene = CanvasSceneSnapshot {
        objects: vec![proxy, mesh(0.)],
        ..Default::default()
    };
    assert_eq!(
        pointer_target(camera, &scene, [0.5; 2], 1.)
            .picked_object_id
            .as_deref(),
        Some("topology-edge")
    );
    let front = front_surface_target(camera, &scene, [0.5; 2], 1.);
    assert_eq!(front.picked_object_id.as_deref(), Some("mesh"));
    assert!(front.pointer_surface_blocked_reason.is_none());
}
