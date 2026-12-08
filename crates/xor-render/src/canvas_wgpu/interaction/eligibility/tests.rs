//! 同一资格Owner区分只读几何候选与编辑资格；不启动GPU、不复制policy。
use super::*;
use crate::canvas_scene::{CanvasInteractionRole, CanvasSceneShape};

#[test]
fn readonly_geometry_candidate_preserves_selectable_hidden_mask_and_role_policies() {
    let mut object = CanvasSceneObject::new("author", CanvasSceneShape::Cube);
    object.selectable = false;
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    let geometry =
        |scene: &CanvasSceneSnapshot, mask| target_geometry_eligible(scene, "author", mask);
    assert!(geometry(&scene, None));
    assert!(visible_surface_eligible(&scene, &scene.objects[0], None));
    assert!(!target_eligible(&scene, "author", None));
    scene.objects[0].selectable = true;
    assert!(target_eligible(&scene, "author", None));
    scene.objects[0].selectable = false;
    scene.objects[0].visible = false;
    assert!(!geometry(&scene, None));
    scene.objects[0].visible = true;
    assert!(!geometry(&scene, Some(CanvasLayerMask::NONE)));
    scene.objects[0].interaction_role = CanvasInteractionRole::VisualFeedback;
    assert!(!geometry(&scene, None));
    assert!(!visible_surface_eligible(&scene, &scene.objects[0], None));
    scene.objects[0].interaction_role = CanvasInteractionRole::DisplayHelper;
    scene.objects[0].selectable = true;
    assert!(!geometry(&scene, None));
    assert!(!target_eligible(&scene, "author", None));
    assert!(!visible_surface_eligible(&scene, &scene.objects[0], None));
    scene.objects[0].selectable = false;
    scene.objects[0].interaction_role = CanvasInteractionRole::SelectionProxy;
    assert!(geometry(&scene, None));
    assert!(!target_eligible(&scene, "author", None));
    assert!(!target_geometry_eligible(&scene, "missing", None));
}
