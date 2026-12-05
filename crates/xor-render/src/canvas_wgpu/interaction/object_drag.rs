//! 工作平面对象拖动的预览与提交。
use super::*;
impl SceneInteractionController {
    pub(super) fn preview_object_drag(
        &mut self,
        camera: &impl InteractionCamera,
        interaction_mode: CanvasInteractionMode,
        input: &CanvasPointerInput,
        aspect_ratio: f32,
        outcome: &mut CanvasInputOutcome,
    ) {
        let CanvasInteractionMode::SelectOnWorkplane { origin, normal } = interaction_mode else {
            return;
        };
        let pointer = [input.normalized_x, input.normalized_y];
        let Some(current) = project_workplane(*camera, pointer, aspect_ratio, origin, normal)
        else {
            return;
        };
        let Some(active) = self.active_object_drag.as_mut() else {
            return;
        };
        let delta = subtract(current, active.start_world);
        active.current_pointer = pointer;
        let pointer_delta = [
            active.current_pointer[0] - active.start_pointer[0],
            active.current_pointer[1] - active.start_pointer[1],
        ];
        let moved = pointer_delta[0].hypot(pointer_delta[1]) >= POINTER_DRAG_THRESHOLD;
        let phase = if moved && !active.dragged {
            active.dragged = true;
            CanvasObjectDragPhase::Begin
        } else if active.dragged {
            CanvasObjectDragPhase::Preview
        } else {
            return;
        };
        active.current_world = current;
        outcome
            .object_drag_interactions
            .push(CanvasObjectDragInteraction {
                object_id: active.object_id.clone(),
                phase,
                start_world: active.start_world,
                current_world: current,
                delta_world: delta,
            });
    }

    pub(super) fn commit_object_drag(
        &mut self,
        camera: &impl InteractionCamera,
        interaction_mode: CanvasInteractionMode,
        input: &CanvasPointerInput,
        aspect_ratio: f32,
        outcome: &mut CanvasInputOutcome,
    ) {
        let Some(mut active) = self.active_object_drag.take() else {
            return;
        };
        active.current_pointer = [input.normalized_x, input.normalized_y];
        if let CanvasInteractionMode::SelectOnWorkplane { origin, normal } = interaction_mode {
            if let Some(current) = project_workplane(
                *camera,
                [input.normalized_x, input.normalized_y],
                aspect_ratio,
                origin,
                normal,
            ) {
                active.current_world = current;
            }
        }
        let delta_world = subtract(active.current_world, active.start_world);
        let pointer_delta = [
            active.current_pointer[0] - active.start_pointer[0],
            active.current_pointer[1] - active.start_pointer[1],
        ];
        let coalesced_begin =
            !active.dragged && pointer_delta[0].hypot(pointer_delta[1]) >= POINTER_DRAG_THRESHOLD;
        active.dragged |= coalesced_begin;
        if coalesced_begin {
            outcome
                .object_drag_interactions
                .push(CanvasObjectDragInteraction {
                    object_id: active.object_id.clone(),
                    phase: CanvasObjectDragPhase::Begin,
                    start_world: active.start_world,
                    current_world: active.current_world,
                    delta_world,
                });
        }
        if active.dragged {
            outcome
                .object_drag_interactions
                .push(CanvasObjectDragInteraction {
                    object_id: active.object_id,
                    phase: CanvasObjectDragPhase::Commit,
                    start_world: active.start_world,
                    current_world: active.current_world,
                    delta_world,
                });
        } else {
            outcome.selection_requested = true;
            outcome.selection_additive =
                input.modifiers.shift || input.modifiers.ctrl || input.modifiers.meta;
            outcome.picked_object_id = Some(active.object_id);
            if input.phase == CanvasPointerPhase::DoubleClick {
                outcome.double_clicked_object_id = outcome.picked_object_id.clone();
            }
            outcome.picked_world_position = Some(active.current_world);
            outcome.selection_workplane_point = Some(active.current_world);
            if let CanvasInteractionMode::SelectOnWorkplane { origin, normal } = interaction_mode {
                let pointer = [input.normalized_x, input.normalized_y];
                let offset = [pointer[0] + 0.012 / aspect_ratio.max(1.0e-6), pointer[1]];
                outcome.selection_workplane_tolerance =
                    project_workplane(*camera, offset, aspect_ratio, origin, normal)
                        .map(|other| distance(active.current_world, other));
            }
        }
    }
}
