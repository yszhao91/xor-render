//! 最近GPU身份拒绝不能重新解释成背景或旧CPU候选；此叶仅验证交付合同。
use super::*;
use crate::canvas_scene::{CanvasSceneObject, CanvasSceneShape};

#[test]
fn gpu_nearest_noneditable_and_unknown_identity_never_reuse_cpu_selection() {
    let mut surface = CanvasSceneObject::new("readonly-front", CanvasSceneShape::Plane);
    assert!(selection_block_reason(Some(&surface)).is_none());
    surface.selectable = false;
    for object in [Some(&surface), None] {
        let mut result = CanvasInputOutcome {
            selection_requested: true,
            picked_object_id: Some("behind".into()),
            picked_object_ids: vec!["behind".into()],
            double_clicked_object_id: Some("behind".into()),
            picked_world_position: Some([0.0, 0.0, -1.0]),
            selection_workplane_point: Some([0.0; 3]),
            ..Default::default()
        };
        block_selection(&mut result, selection_block_reason(object).unwrap());
        assert!(!result.selection_requested);
        assert!(result.pointer_surface_blocked_reason.is_some());
        assert!(result.picked_object_id.is_none() && result.picked_object_ids.is_empty());
        assert!(result.double_clicked_object_id.is_none());
        assert!(result.picked_world_position.is_none());
        assert!(result.selection_workplane_point.is_none());
        let mut merged = CanvasInputOutcome {
            camera_changed: true,
            ..Default::default()
        };
        merge_object_pick_selection(&mut merged, result);
        assert!(merged.camera_changed, "晚到选择不抹掉本帧即时导航");
        assert!(!merged.selection_requested && merged.picked_object_id.is_none());
        assert!(merged.pointer_surface_blocked_reason.is_some());
    }
    surface.selectable = true;
    surface.visible = false;
    assert!(selection_block_reason(Some(&surface)).is_some());
}
