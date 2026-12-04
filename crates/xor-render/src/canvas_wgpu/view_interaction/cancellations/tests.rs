//! 原点切换同时交付旧挂起取消与仍活动的实际多视图事务。
use super::*;
use crate::{
    canvas::{CanvasPointerButton, CanvasPointerPhase, PhysicalCanvasRect},
    canvas_scene::{
        CanvasLayerMask, CanvasObjectDragPhase, CanvasSceneObject, CanvasSceneShape,
        CanvasStandardView,
    },
};

fn request(id: &str) -> RenderCanvasRequest {
    let mut orbit = OrbitCamera::default();
    orbit.standard_view(CanvasStandardView::Front);
    RenderCanvasRequest {
        id: id.into(),
        rect: PhysicalCanvasRect::new(0, 0, 400, 400),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0; 4],
        auxiliary_outputs: Default::default(),
        view_camera: Some(RenderViewCamera {
            camera: CanvasSceneCamera {
                cull_mask: CanvasLayerMask::ALL,
                ..orbit.scene_camera()
            },
            cut_revision: 1,
            visibility_distance: Default::default(),
        }),
    }
}

fn arm_actual_drag(
    bank: &mut ViewInteractions,
    request: &RenderCanvasRequest,
    scene: &CanvasSceneSnapshot,
) {
    let entry = bank.entry(request).unwrap();
    let center = entry.navigation.view.project_world([0.0; 3]).unwrap();
    let input = |phase, point: [f32; 2]| CanvasPointerInput {
        phase,
        button: Some(CanvasPointerButton::Left),
        normalized_x: point[0],
        normalized_y: point[1],
        delta_x: 0.0,
        delta_y: 0.0,
        modifiers: Default::default(),
    };
    let preview = entry.interaction.handle_inputs(
        &mut entry.navigation,
        scene,
        CanvasGizmoMode::Hidden,
        CanvasInteractionMode::SelectOnWorkplane {
            origin: [0.0; 3],
            normal: [0.0, 0.0, 1.0],
        },
        &[
            input(CanvasPointerPhase::Down, center),
            input(CanvasPointerPhase::Move, [center[0] + 0.05, center[1]]),
        ],
        1.0,
    );
    assert_eq!(preview.object_drag_interactions.len(), 1);
    assert_eq!(
        preview.object_drag_interactions[0].phase,
        CanvasObjectDragPhase::Begin
    );
}

#[test]
fn world_view_retirement_keeps_pending_and_active_cancels_and_releases_all_entries() {
    let mut object = CanvasSceneObject::new("dragged", CanvasSceneShape::Sphere);
    object.selected = true;
    object.pick_path = vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let mut bank = ViewInteractions::default();
    let mut first = request("pending");
    arm_actual_drag(&mut bank, &first, &scene);
    first.view_camera.as_mut().unwrap().cut_revision += 1;
    bank.entry(&first).unwrap();
    assert_eq!(
        bank.entries["pending"]
            .pending_cancel
            .object_drag_interactions
            .len(),
        1
    );
    arm_actual_drag(&mut bank, &request("active"), &scene);
    bank.entry(&request("empty")).unwrap();
    let outcomes = bank.take_coordinate_cancellations();
    assert_eq!(outcomes.len(), 2);
    assert_eq!(
        outcomes
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["active", "pending"]
    );
    for (_, outcome) in outcomes {
        assert_eq!(outcome.object_drag_interactions.len(), 1);
        assert_eq!(
            outcome.object_drag_interactions[0].phase,
            CanvasObjectDragPhase::Cancel
        );
    }
    assert!(bank.entries.is_empty());
    assert!(bank.take_coordinate_cancellations().is_empty());
}
