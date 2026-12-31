//! 关闭或切焦点只取消该view的事务；take保证同一Cancel不会重复交付。
use super::*;
impl SceneInteractionController {
    pub(in crate::canvas_wgpu) fn cancel(&mut self) -> CanvasInputOutcome {
        let mut outcome = CanvasInputOutcome::default();
        if let Some(active) = self.active_gizmo.take() {
            outcome.gizmo_interactions.push(CanvasGizmoInteraction {
                object_id: active.object_id,
                mode: active.mode,
                axis: active.axis,
                coupling: active.coupling,
                space: active.space,
                phase: CanvasGizmoPhase::Cancel,
                amount: active.last_amount,
            });
        }
        if let Some(active) = self
            .active_object_drag
            .take()
            .filter(|active| active.dragged)
        {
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
        // 只有实际交付的预览回滚才携带清理观察；冷/重复取消保持原空回执。
        // 普通hover离开由原Canvas的Leave或宿主显式视图生命周期负责。
        outcome.hover_requested =
            !outcome.gizmo_interactions.is_empty() || !outcome.object_drag_interactions.is_empty();
        self.active_selection = None;
        self.compass_pressed = None;
        self.suppress_next_click = true;
        outcome
    }
}
