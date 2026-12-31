//! 左键选择、预览与提交；保留按下对象身份。
use super::*;
impl SceneInteractionController {
    pub(super) fn begin_left_interaction(
        &mut self,
        camera: &impl InteractionCamera,
        scene: &CanvasSceneSnapshot,
        modes: (CanvasGizmoMode, CanvasInteractionMode),
        input: &CanvasPointerInput,
        geometry: PointerGeometry<'_>,
        outcome: &mut CanvasInputOutcome,
    ) {
        let aspect_ratio = geometry.aspect();
        let (gizmo_mode, interaction_mode) = modes;
        let pointer = [input.normalized_x, input.normalized_y];
        let additive = input.modifiers.shift || input.modifiers.ctrl || input.modifiers.meta;
        outcome.selection_additive = additive;
        if self.begin_component_guide(*camera, scene, pointer, aspect_ratio, outcome) {
            return;
        }
        if gizmo_mode != CanvasGizmoMode::Hidden {
            if let Some(selected) = scene.objects.iter().find(|object| {
                object.selected
                    && eligible(scene, object, camera.mask())
                    && self
                        .guide_selection
                        .as_ref()
                        .is_none_or(|s| s.allows_transform(&object.id))
            }) {
                self.guide_layout = self.guide_height.and_then(|h| {
                    crate::canvas_wgpu::guides::layout::Layout::for_space(
                        *camera,
                        selected,
                        aspect_ratio,
                        h,
                        self.guide_space,
                        gizmo_mode,
                    )
                });
                let hit = if self.guide_height.is_some() {
                    self.guide_layout
                        .and_then(|g| g.handle(gizmo_mode, pointer))
                } else {
                    pick_gizmo(*camera, selected, pointer, aspect_ratio)
                        .map(|axis| (axis, CanvasGizmoCoupling::Single))
                };
                if let Some((axis, coupling)) = hit {
                    self.active_gizmo = Some(ActiveGizmo {
                        object_id: selected.id.clone(),
                        mode: gizmo_mode,
                        axis,
                        coupling,
                        space: self.guide_space,
                        scalar: None,
                        basis: selected.gizmo_basis,
                        start: pointer,
                        last_amount: 0.0,
                    });
                    outcome.gizmo_interactions.push(CanvasGizmoInteraction {
                        object_id: selected.id.clone(),
                        mode: gizmo_mode,
                        axis,
                        coupling,
                        space: self.guide_space,
                        phase: CanvasGizmoPhase::Begin,
                        amount: 0.0,
                    });
                    return;
                }
            }
        }

        let mut pressed_object_id = None;
        if let CanvasInteractionMode::SelectOnWorkplane { origin, normal } = interaction_mode {
            if let Some(start_world) =
                project_workplane(*camera, pointer, aspect_ratio, origin, normal)
            {
                let (ray, _) = camera.ray_segment(pointer, aspect_ratio);
                if let Some(object) =
                    pick_object_with_geometry(*camera, scene, &ray, pointer, geometry)
                {
                    if object.selected {
                        self.active_object_drag = Some(ActiveObjectDrag {
                            object_id: object.id.clone(),
                            start_pointer: pointer,
                            current_pointer: pointer,
                            start_world,
                            current_world: start_world,
                            dragged: false,
                        });
                        return;
                    }
                    pressed_object_id = Some(object.id.clone());
                }
            }
        }

        self.active_selection = Some(ActiveSelection {
            start: pointer,
            current: pointer,
            additive,
            dragged: false,
            pressed_object_id,
        });
    }

    pub(super) fn preview_selection(
        &mut self,
        camera: &impl InteractionCamera,
        interaction_mode: CanvasInteractionMode,
        input: &CanvasPointerInput,
        geometry: PointerGeometry<'_>,
        outcome: &mut CanvasInputOutcome,
    ) {
        let aspect_ratio = geometry.aspect();
        let Some(active) = self.active_selection.as_mut() else {
            return;
        };
        active.current = [input.normalized_x, input.normalized_y];
        if active.pressed_object_id.is_none() {
            active.dragged |= geometry.dragged(active.start, active.current, true);
        }
        if active.dragged {
            outcome.selection_preview_crossing = active.current[0] < active.start[0];
            if let CanvasInteractionMode::SelectOnWorkplane { origin, normal } = interaction_mode {
                let corners = geometry.selection_corners(active.start, active.current);
                let projected = corners.map(|pointer| {
                    project_workplane(*camera, pointer, aspect_ratio, origin, normal)
                });
                if let [Some(first), Some(second), Some(third), Some(fourth)] = projected {
                    outcome.selection_preview_workplane_quad = Some([first, second, third, fourth]);
                }
            }
        }
    }

    pub(super) fn commit_selection(
        &mut self,
        camera: &impl InteractionCamera,
        scene: &CanvasSceneSnapshot,
        interaction_mode: CanvasInteractionMode,
        input: &CanvasPointerInput,
        geometry: PointerGeometry<'_>,
        outcome: &mut CanvasInputOutcome,
    ) {
        let aspect_ratio = geometry.aspect();
        let Some(mut active) = self.active_selection.take() else {
            return;
        };
        active.current = if active.pressed_object_id.is_some() {
            active.start
        } else {
            [input.normalized_x, input.normalized_y]
        };
        // 原生事件可能因帧合并、远程输入或高负载省略中间 Move。
        // 提交时必须使用最终释放位置重新判定拖拽，不能只依赖预览阶段。
        active.dragged |= geometry.dragged(active.start, active.current, false);
        outcome.selection_requested = true;
        outcome.selection_additive = active.additive;
        outcome.selection_crossing = active.dragged && active.current[0] < active.start[0];
        let corners = active
            .dragged
            .then(|| geometry.selection_corners(active.start, active.current));
        if let CanvasInteractionMode::SelectOnWorkplane { origin, normal } = interaction_mode {
            if let Some(corners) = corners {
                let projected = corners.map(|pointer| {
                    project_workplane(*camera, pointer, aspect_ratio, origin, normal)
                });
                if let [Some(first), Some(second), Some(third), Some(fourth)] = projected {
                    outcome.selection_workplane_quad = Some([first, second, third, fourth]);
                }
            } else if let Some(point) =
                project_workplane(*camera, active.current, aspect_ratio, origin, normal)
            {
                outcome.selection_workplane_point = Some(point);
                let offset = geometry.adjacent(active.current);
                outcome.selection_workplane_tolerance =
                    project_workplane(*camera, offset, aspect_ratio, origin, normal)
                        .map(|other| distance(point, other));
            }
        }
        if let Some(corners) = corners {
            outcome.selection_volume_rays = Some(corners.map(|pointer| {
                let (ray, maximum_distance) = camera.ray_segment(pointer, aspect_ratio);
                CanvasSelectionRay {
                    origin: [ray.origin.x, ray.origin.y, ray.origin.z],
                    direction: [ray.direction.x, ray.direction.y, ray.direction.z],
                    maximum_distance,
                }
            }));
            outcome.picked_object_ids =
                pick_objects_in_rect(*camera, scene, corners[0], corners[2], aspect_ratio)
                    .into_iter()
                    .map(|object| object.id.clone())
                    .collect();
        } else {
            let (ray, maximum_distance) = camera.ray_segment(active.current, aspect_ratio);
            let tolerance_pointer = geometry.adjacent(active.current);
            let (tolerance_ray, tolerance_maximum) =
                camera.ray_segment(tolerance_pointer, aspect_ratio);
            outcome.selection_ray = Some(CanvasSelectionRay {
                origin: [ray.origin.x, ray.origin.y, ray.origin.z],
                direction: [ray.direction.x, ray.direction.y, ray.direction.z],
                maximum_distance,
            });
            outcome.selection_tolerance_ray = Some(CanvasSelectionRay {
                origin: [
                    tolerance_ray.origin.x,
                    tolerance_ray.origin.y,
                    tolerance_ray.origin.z,
                ],
                direction: [
                    tolerance_ray.direction.x,
                    tolerance_ray.direction.y,
                    tolerance_ray.direction.z,
                ],
                maximum_distance: tolerance_maximum,
            });
            let picked = active
                .pressed_object_id
                .as_ref()
                .and_then(|id| {
                    scene
                        .objects
                        .iter()
                        .find(|object| &object.id == id && eligible(scene, object, camera.mask()))
                })
                .or_else(|| {
                    pick_object_with_geometry(*camera, scene, &ray, active.current, geometry)
                });
            if let Some(object) = picked {
                outcome.picked_world_position = picked_world_position(&ray, object);
                outcome.picked_object_id = Some(object.id.clone());
            }
        }
    }
}
