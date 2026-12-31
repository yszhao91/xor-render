//! 输入路由与终止事件调度。
use super::*;
impl SceneInteractionController {
    pub(in crate::canvas_wgpu) fn handle_inputs(
        &mut self,
        camera: &mut impl NavigableCamera,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        interaction_mode: CanvasInteractionMode,
        inputs: &[CanvasPointerInput],
        aspect_ratio: f32,
    ) -> CanvasInputOutcome {
        self.handle_inputs_with_geometry(
            camera,
            scene,
            (gizmo_mode, interaction_mode),
            inputs,
            PointerGeometry::Legacy(aspect_ratio),
        )
    }

    /// 真实像素批次与兼容批次共用同一事务实现，单位只由原上下文提供。
    pub(in crate::canvas_wgpu) fn handle_inputs_with_geometry(
        &mut self,
        camera: &mut impl NavigableCamera,
        scene: &CanvasSceneSnapshot,
        modes: (CanvasGizmoMode, CanvasInteractionMode),
        inputs: &[CanvasPointerInput],
        geometry: PointerGeometry<'_>,
    ) -> CanvasInputOutcome {
        let (gizmo_mode, interaction_mode) = modes;
        let aspect_ratio = geometry.aspect();
        let mut outcome = CanvasInputOutcome::default();
        self.validate_active(scene, camera.mask(), &mut outcome);
        for input in inputs {
            if input.phase == CanvasPointerPhase::Leave {
                outcome.hover_requested = true;
                outcome.hovered_object_id = None;
                outcome.selection_ray = None;
                outcome.pointer_pixel_context = None;
                continue;
            }
            if self.compass_input(camera, input, aspect_ratio, &mut outcome) {
                continue;
            }
            outcome.camera_changed |= camera.handle_input(input, aspect_ratio);
            let workplane = match interaction_mode {
                CanvasInteractionMode::Workplane { origin, normal } => {
                    Some((origin, normal, false))
                }
                CanvasInteractionMode::SelectOnWorkplane { origin, normal } => {
                    Some((origin, normal, true))
                }
                CanvasInteractionMode::Navigate => None,
            };
            if let Some((origin, normal, selection_enabled)) = workplane {
                let pointer = [input.normalized_x, input.normalized_y];
                if matches!(
                    input.phase,
                    CanvasPointerPhase::Move | CanvasPointerPhase::Down
                ) {
                    if let Some(point) =
                        project_workplane(*camera, pointer, aspect_ratio, origin, normal)
                    {
                        outcome.workplane_hover = Some(point);
                        let offset = geometry.adjacent(pointer);
                        outcome.workplane_tolerance =
                            project_workplane(*camera, offset, aspect_ratio, origin, normal)
                                .map(|other| distance(point, other));
                        if input.phase == CanvasPointerPhase::Down
                            && input.button == Some(CanvasPointerButton::Left)
                        {
                            outcome.workplane_clicks.push(point);
                        }
                        if input.phase == CanvasPointerPhase::Down
                            && input.button == Some(CanvasPointerButton::Right)
                        {
                            outcome.workplane_finish_requested = true;
                        }
                    }
                }
                if !selection_enabled {
                    continue;
                }
                if input.phase == CanvasPointerPhase::Move {
                    let (ray, maximum_distance) = camera.ray_segment(pointer, aspect_ratio);
                    outcome.selection_ray = Some(CanvasSelectionRay {
                        origin: [ray.origin.x, ray.origin.y, ray.origin.z],
                        direction: [ray.direction.x, ray.direction.y, ray.direction.z],
                        maximum_distance,
                    });
                    outcome.hover_requested = true;
                    outcome.hovered_object_id =
                        pick_object_with_geometry(*camera, scene, &ray, pointer, geometry)
                            .map(|object| object.id.clone());
                }
            }
            if workplane.is_none()
                && input.phase == CanvasPointerPhase::Move
                && input.button.is_none()
            {
                let pointer = [input.normalized_x, input.normalized_y];
                let (ray, maximum_distance) = camera.ray_segment(pointer, aspect_ratio);
                outcome.hover_requested = true;
                outcome.selection_ray = Some(CanvasSelectionRay {
                    origin: [ray.origin.x, ray.origin.y, ray.origin.z],
                    direction: [ray.direction.x, ray.direction.y, ray.direction.z],
                    maximum_distance,
                });
                outcome.hovered_object_id =
                    pick_object_with_geometry(*camera, scene, &ray, pointer, geometry)
                        .map(|object| object.id.clone());
            }
            if input.button != Some(CanvasPointerButton::Left) {
                continue;
            }
            if input.phase == CanvasPointerPhase::Down {
                self.suppress_next_click = false;
            }
            if input.phase == CanvasPointerPhase::Click && self.suppress_next_click {
                self.suppress_next_click = false;
                continue;
            }
            if matches!(
                input.phase,
                CanvasPointerPhase::Click | CanvasPointerPhase::DoubleClick
            ) && self.active_gizmo.is_none()
                && self.active_selection.is_none()
                && self.active_object_drag.is_none()
            {
                self.suppress_next_click = false;
                self.begin_left_interaction(
                    camera,
                    scene,
                    (gizmo_mode, interaction_mode),
                    input,
                    geometry,
                    &mut outcome,
                );
            }
            let terminal_had_active = self.active_gizmo.is_some()
                || self.active_selection.is_some()
                || self.active_object_drag.is_some();
            match input.phase {
                CanvasPointerPhase::Down => {
                    self.begin_left_interaction(
                        camera,
                        scene,
                        (gizmo_mode, interaction_mode),
                        input,
                        geometry,
                        &mut outcome,
                    );
                }
                CanvasPointerPhase::Move => {
                    if self.active_gizmo.is_some() {
                        self.preview_gizmo(camera, scene, input, aspect_ratio, &mut outcome);
                    } else if self.active_object_drag.is_some() {
                        self.preview_object_drag(
                            camera,
                            interaction_mode,
                            input,
                            aspect_ratio,
                            &mut outcome,
                        );
                    } else {
                        self.preview_selection(
                            camera,
                            interaction_mode,
                            input,
                            geometry,
                            &mut outcome,
                        );
                    }
                }
                CanvasPointerPhase::Up
                | CanvasPointerPhase::Click
                | CanvasPointerPhase::DoubleClick => {
                    if self.active_gizmo.is_some() {
                        if self.guide_height.is_some() {
                            // 合并输入可能省略最后一条 Move，释放位置仍参与同一次事务。
                            self.preview_gizmo(camera, scene, input, aspect_ratio, &mut outcome);
                        }
                        let double_clicked_object = (input.phase
                            == CanvasPointerPhase::DoubleClick)
                            .then_some(self.active_gizmo.as_ref())
                            .flatten()
                            .filter(|active| {
                                active.scalar.is_none() && active.last_amount.abs() <= 1.0e-5
                                    && !matches!(active.coupling, CanvasGizmoCoupling::Plane { amount, .. } if amount.abs() > 1.0e-5)
                            })
                            .map(|active| active.object_id.clone());
                        self.commit_gizmo(&mut outcome);
                        if let Some(object_id) = double_clicked_object {
                            // 双击可能落在已选对象原点处的 Gizmo 上。零位移时先闭合
                            // Gizmo 事务，再保留对象双击语义；真实拖拽仍由 Gizmo 独占。
                            outcome.selection_requested = true;
                            outcome.picked_object_id = Some(object_id.clone());
                            outcome.double_clicked_object_id = Some(object_id);
                        }
                    } else if self.active_object_drag.is_some() {
                        self.commit_object_drag(
                            camera,
                            interaction_mode,
                            input,
                            aspect_ratio,
                            &mut outcome,
                        );
                    } else {
                        self.commit_selection(
                            camera,
                            scene,
                            interaction_mode,
                            input,
                            geometry,
                            &mut outcome,
                        );
                    }
                    if input.phase == CanvasPointerPhase::Up {
                        self.suppress_next_click |= terminal_had_active;
                    }
                }
                CanvasPointerPhase::Wheel | CanvasPointerPhase::Leave => {}
            }
        }
        geometry.attach(*camera, inputs, &mut outcome);
        outcome
    }
}

#[cfg(test)]
#[path = "input/hover_tests.rs"]
mod hover_tests;
