//! Transform Gizmo 预览与终止事务。
use super::*;
impl SceneInteractionController {
    pub(super) fn preview_gizmo(
        &mut self,
        camera: &impl InteractionCamera,
        scene: &CanvasSceneSnapshot,
        input: &CanvasPointerInput,
        aspect_ratio: f32,
        outcome: &mut CanvasInputOutcome,
    ) {
        let Some(active) = self.active_gizmo.as_mut() else {
            return;
        };
        let Some(object) = scene
            .objects
            .iter()
            .find(|object| object.id == active.object_id)
        else {
            self.active_gizmo = None;
            return;
        };
        let current = [input.normalized_x, input.normalized_y];
        let value = match self.guide_layout {
            Some(g) => g.amount(
                object,
                active.axis,
                active.mode,
                active.start,
                current,
                active.last_amount,
            ),
            None => drag_amount(*camera, object, active, current, aspect_ratio),
        };
        let Some(amount) = value else {
            return;
        };
        if (amount - active.last_amount).abs() <= 1.0e-5 {
            return;
        }
        active.last_amount = amount;
        outcome.gizmo_interactions.push(CanvasGizmoInteraction {
            object_id: active.object_id.clone(),
            mode: active.mode,
            axis: active.axis,
            phase: CanvasGizmoPhase::Preview,
            amount,
        });
    }

    pub(super) fn commit_gizmo(&mut self, outcome: &mut CanvasInputOutcome) {
        let Some(active) = self.active_gizmo.take() else {
            return;
        };
        outcome.gizmo_interactions.push(CanvasGizmoInteraction {
            object_id: active.object_id,
            mode: active.mode,
            axis: active.axis,
            phase: CanvasGizmoPhase::Commit,
            amount: active.last_amount,
        });
    }
}
