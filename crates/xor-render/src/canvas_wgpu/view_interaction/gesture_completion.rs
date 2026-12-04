//! 领域接管的手势仍由原view Controller闭合尾Click，既有Cancel与新入口共用一份正文。
use super::*;

pub(super) fn cancel_entry(entry: &mut ViewInteraction) -> CanvasInputOutcome {
    let mut outcome = entry.interaction.cancel();
    outcome
        .gizmo_interactions
        .extend(std::mem::take(&mut entry.pending_cancel.gizmo_interactions));
    outcome.object_drag_interactions.extend(std::mem::take(
        &mut entry.pending_cancel.object_drag_interactions,
    ));
    entry.navigation.reset_gesture();
    outcome
}

impl ViewInteractions {
    fn cancel_for_request(
        &mut self,
        request: &RenderCanvasRequest,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        // entry沿原request/完整相机/16视图预算准入，已有orbit仅取消手势、不重装相机。
        Ok(cancel_entry(self.entry(request)?))
    }
}

impl WgpuCanvasRenderer {
    /// 领域已消费Down/Up时借原Controller取消及尾Click屏障；必须把返回Cancel交给原事务桥。
    /// 冷view也沿真实request建立原状态，后续真正Down仍由原控制器解除屏障。
    pub fn cancel_view_interaction_for_request(
        &mut self,
        request: &RenderCanvasRequest,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        if request.view_camera.is_none() {
            return Ok(self.interaction.cancel());
        }
        self.view_interactions.cancel_for_request(request)
    }
}

#[cfg(test)]
mod tests;
