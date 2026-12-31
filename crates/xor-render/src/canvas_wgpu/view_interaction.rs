//! 显式view的有界手势状态；渲染和查询仍以实际request相机为权威。
use super::interaction::{InteractionCamera, NavigableCamera};
use super::views::ViewCamera;
use super::*;
use crate::canvas::{RenderCanvasProfile, RenderCanvasRequest, RenderViewCamera};
mod cancellations;
mod commands;
mod gesture_completion;
mod navigation;
mod queries;
mod reference_query;
mod spatial_queries;
mod surface_sample;
#[cfg(test)]
mod tests;
use navigation::ViewNavigation;

#[derive(Default)]
pub(super) struct ViewInteractions {
    entries: HashMap<String, ViewInteraction>,
}
struct ViewInteraction {
    navigation: ViewNavigation,
    source: RenderViewCamera,
    interaction: SceneInteractionController,
    pending_cancel: CanvasInputOutcome,
}
impl ViewInteractions {
    fn entry(
        &mut self,
        request: &RenderCanvasRequest,
    ) -> Result<&mut ViewInteraction, CanvasRenderError> {
        if request.id.is_empty() {
            return Err(super::views::invalid("", "交互view身份不能为空"));
        }
        let source = request
            .view_camera
            .ok_or_else(|| super::views::invalid(&request.id, "显式交互需要完整view相机"))?;
        let parsed =
            ViewCamera::from_scene(source.camera, [request.rect.width, request.rect.height])
                .map_err(|error| with_view_id(error, &request.id))?;
        if !self.entries.contains_key(&request.id) && self.entries.len() >= 16 {
            return Err(super::views::invalid(&request.id, "交互view上限为16"));
        }
        let entry = self
            .entries
            .entry(request.id.clone())
            .or_insert_with(|| ViewInteraction {
                navigation: ViewNavigation::new(parsed),
                source,
                interaction: SceneInteractionController::default(),
                pending_cancel: CanvasInputOutcome::default(),
            });
        if entry.source != source
            || entry.navigation.view.projection_extent() != parsed.projection_extent()
        {
            let cancelled = entry.interaction.cancel();
            entry.navigation = ViewNavigation::new(parsed);
            entry.source = source;
            entry
                .pending_cancel
                .gizmo_interactions
                .extend(cancelled.gizmo_interactions);
            entry
                .pending_cancel
                .object_drag_interactions
                .extend(cancelled.object_drag_interactions);
        } else {
            // Resize只更新数学范围；不能把导航pose每帧重装成作者启动相机。
            entry.navigation.view = parsed;
        }
        Ok(entry)
    }
}
impl WgpuCanvasRenderer {
    /// 原request归一化输入与原投影范围同源；输出相机写回request后参与真实帧解析。
    pub fn handle_view_pointer_inputs(
        &mut self,
        request: &mut RenderCanvasRequest,
        inputs: &[CanvasPointerInput],
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        self.handle_view_pointer_inputs_in(request, inputs, None)
    }
    /// 真实viewport/DPI/半径入口；hover、单击、框选启动及工作平面共用像素单位。
    pub fn handle_view_pointer_inputs_with_pixel_context(
        &mut self,
        request: &mut RenderCanvasRequest,
        inputs: &[CanvasPointerInput],
        pixels: &crate::canvas_scene::CanvasPixelQueryContext,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        if !pixels.matches_view(request) {
            return Err(super::views::invalid(
                &request.id,
                "输入像素单位不属于当前视口",
            ));
        }
        self.handle_view_pointer_inputs_in(request, inputs, Some(pixels))
    }
    fn handle_view_pointer_inputs_in(
        &mut self,
        request: &mut RenderCanvasRequest,
        inputs: &[CanvasPointerInput],
        pixels: Option<&crate::canvas_scene::CanvasPixelQueryContext>,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        let geometry = pixels.map_or(
            super::interaction::PointerGeometry::Legacy(
                request.rect.width as f32 / request.rect.height.max(1) as f32,
            ),
            super::interaction::PointerGeometry::Pixels,
        );
        let guide = self
            .guides
            .mode
            .filter(|_| request.profile == RenderCanvasProfile::Scene3D);
        let height = guide.map(|_| request.rect.height as f32);
        let space = guide.and(self.guides.space);
        let selection = guide
            .filter(|_| self.guides.icons)
            .and_then(|_| self.guides.selection.clone());
        if request.view_camera.is_none() {
            self.interaction.guide_height = height;
            self.interaction.guide_compass = self.guides.icons;
            self.interaction.guide_space = space;
            self.interaction.guide_selection = selection;
            return Ok(self.interaction.handle_inputs_with_geometry(
                &mut self.camera,
                &self.scene_snapshot,
                (guide.unwrap_or(self.gizmo_mode), self.interaction_mode),
                inputs,
                geometry,
            ));
        }
        if inputs.iter().any(|input| {
            ![
                input.normalized_x,
                input.normalized_y,
                input.delta_x,
                input.delta_y,
            ]
            .into_iter()
            .all(f32::is_finite)
        }) {
            return Err(super::views::invalid(&request.id, "指针坐标及增量必须有限"));
        }
        if inputs.iter().any(|input| {
            matches!(
                input.phase,
                crate::canvas::CanvasPointerPhase::Down
                    | crate::canvas::CanvasPointerPhase::Click
                    | crate::canvas::CanvasPointerPhase::DoubleClick
                    | crate::canvas::CanvasPointerPhase::Wheel
            ) && ![input.normalized_x, input.normalized_y]
                .into_iter()
                .all(|value| (0.0..=1.0).contains(&value))
        }) {
            return Err(super::views::invalid(
                &request.id,
                "新的交互必须位于原request归一化范围内",
            ));
        }
        let entry = self.view_interactions.entry(request)?;
        entry.interaction.guide_height = height;
        entry.interaction.guide_compass = self.guides.icons;
        entry.interaction.guide_space = space;
        entry.interaction.guide_selection = selection;
        let cancelled = std::mem::take(&mut entry.pending_cancel);
        let mut outcome = if request.profile == RenderCanvasProfile::Game {
            // Game从不导航创作相机，不开始选择或Gizmo事务。
            entry.interaction.cancel()
        } else {
            entry.interaction.handle_inputs_with_geometry(
                &mut entry.navigation,
                &self.scene_snapshot,
                (guide.unwrap_or(self.gizmo_mode), self.interaction_mode),
                inputs,
                geometry,
            )
        };
        outcome
            .gizmo_interactions
            .splice(0..0, cancelled.gizmo_interactions);
        outcome
            .object_drag_interactions
            .splice(0..0, cancelled.object_drag_interactions);
        if std::mem::take(&mut entry.interaction.guide_camera_cut) {
            entry.source.cut_revision = entry.source.cut_revision.wrapping_add(1);
        }
        entry.source.camera = entry.navigation.view.scene_camera();
        request.view_camera = Some(entry.source);
        Ok(outcome)
    }
    /// 切焦点/关闭时只取消指定view，重复调用不再产生Cancel。
    pub fn cancel_view_interaction(&mut self, view_id: &str) -> CanvasInputOutcome {
        self.view_interactions.entries.get_mut(view_id).map_or_else(
            CanvasInputOutcome::default,
            gesture_completion::cancel_entry,
        )
    }
    /// 关闭view释放其手势状态；返回的Cancel仍应由产品事务桥消费。
    pub fn remove_view_interaction(&mut self, view_id: &str) -> CanvasInputOutcome {
        self.view_interactions.entries.remove(view_id).map_or_else(
            CanvasInputOutcome::default,
            |mut entry| {
                let mut outcome = entry.interaction.cancel();
                outcome
                    .gizmo_interactions
                    .extend(entry.pending_cancel.gizmo_interactions);
                outcome
                    .object_drag_interactions
                    .extend(entry.pending_cancel.object_drag_interactions);
                outcome
            },
        )
    }
}

fn with_view_id(error: CanvasRenderError, id: &str) -> CanvasRenderError {
    match error {
        CanvasRenderError::InvalidCanvasView { reason, .. } => super::views::invalid(id, reason),
        other => other,
    }
}
