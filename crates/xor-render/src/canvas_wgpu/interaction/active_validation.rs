//! 无输入帧也终止失效目标；take保证Cancel只交付一次。
use super::{eligibility::target_eligible, *};

impl SceneInteractionController {
    pub(super) fn validate_active(
        &mut self,
        scene: &CanvasSceneSnapshot,
        mask: Option<crate::canvas_scene::CanvasLayerMask>,
        outcome: &mut CanvasInputOutcome,
    ) {
        if self.active_gizmo.as_ref().is_some_and(|active| {
            if let CanvasGizmoCoupling::Property(property) = active.coupling {
                return self.guide_selection.as_ref().is_none_or(|s| {
                    s.entity_id != active.object_id
                        || !crate::canvas_wgpu::guides::components::available(scene, s, property)
                });
            }
            if active.space.is_some() && active.space != self.guide_space {
                return true;
            }
            !target_eligible(scene, &active.object_id, mask)
                || scene
                    .objects
                    .iter()
                    .find(|object| object.id == active.object_id)
                    .is_none_or(|object| object.gizmo_basis != active.basis)
        }) {
            let active = self.active_gizmo.take().expect("刚检查存在的事务");
            outcome.gizmo_interactions.push(CanvasGizmoInteraction {
                object_id: active.object_id,
                mode: active.mode,
                axis: active.axis,
                coupling: active.coupling,
                space: active.space,
                phase: CanvasGizmoPhase::Cancel,
                amount: active.last_amount,
            });
            self.suppress_next_click = true;
        }
        if self
            .active_object_drag
            .as_ref()
            .is_some_and(|active| !target_eligible(scene, &active.object_id, mask))
        {
            let active = self.active_object_drag.take().expect("刚检查存在的事务");
            if active.dragged {
                outcome
                    .object_drag_interactions
                    .push(CanvasObjectDragInteraction {
                        object_id: active.object_id,
                        phase: CanvasObjectDragPhase::Cancel,
                        start_world: active.start_world,
                        current_world: active.current_world,
                        delta_world: subtract(active.current_world, active.start_world),
                    });
            }
            self.suppress_next_click = true;
        }
        if self
            .active_selection
            .as_ref()
            .and_then(|active| active.pressed_object_id.as_deref())
            .is_some_and(|id| !target_eligible(scene, id, mask))
        {
            self.active_selection = None;
            self.suppress_next_click = true;
        }
    }
}
