//! Transform Gizmo 预览与终止事务。
use super::*;
impl ActiveGizmo {
    pub(super) fn event(&self, phase: CanvasGizmoPhase) -> CanvasGizmoInteraction {
        CanvasGizmoInteraction {
            object_id: self.object_id.clone(),
            mode: self.mode,
            axis: self.axis,
            coupling: self.coupling,
            space: self.space,
            phase,
            amount: self.last_amount,
        }
    }
}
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
        let current = [input.normalized_x, input.normalized_y];
        let value = if let Some(handle) = active.scalar {
            let h = self.guide_height.unwrap_or(0.);
            handle
                .delta(active.start, current, [aspect_ratio * h, h])
                .and_then(|amount| {
                    use crate::canvas_scene::CanvasGuideProperty as P;
                    match handle.property {
                        P::SpotOuterAngle | P::CameraFov => Some(amount),
                        _ => active.basis.author_distance(amount),
                    }
                })
                .map(|amount| (amount, active.coupling))
        } else {
            let Some(object) = scene.objects.iter().find(|o| o.id == active.object_id) else {
                return;
            };
            match self.guide_layout {
                Some(g) => g.coupled_amount(
                    object,
                    active.axis,
                    active.mode,
                    active.coupling,
                    [active.start, current],
                    active.last_amount,
                ),
                None => drag_amount(*camera, object, active, current, aspect_ratio)
                    .map(|amount| (amount, active.coupling)),
            }
        };
        let Some((amount, coupling)) = value else {
            return;
        };
        if (amount - active.last_amount).abs() <= 1.0e-5 && coupling == active.coupling {
            return;
        }
        active.last_amount = amount;
        active.coupling = coupling;
        outcome.gizmo_interactions.push(CanvasGizmoInteraction {
            object_id: active.object_id.clone(),
            mode: active.mode,
            axis: active.axis,
            coupling: active.coupling,
            space: active.space,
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
            coupling: active.coupling,
            space: active.space,
            phase: CanvasGizmoPhase::Commit,
            amount: active.last_amount,
        });
    }
}
