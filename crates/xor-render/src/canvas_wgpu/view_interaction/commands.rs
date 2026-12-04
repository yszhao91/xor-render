//! 相机命令只修改目标view并写回实际request，不改场景创作camera。
use super::*;
impl WgpuCanvasRenderer {
    /// 执行目标view的导航命令；Game保持创作相机，只允许宿主更新request。
    pub fn apply_view_camera_command(
        &mut self,
        request: &mut RenderCanvasRequest,
        command: &CanvasCameraCommand,
    ) -> Result<bool, CanvasRenderError> {
        if request.view_camera.is_none() {
            return Ok(self.apply_camera_command(command));
        }
        if request.profile == RenderCanvasProfile::Game {
            return Ok(false);
        }
        // SetView先验证，避免错误相机取消或改变现有交互。
        if let CanvasCameraCommand::SetView(camera) = command {
            ViewCamera::from_scene(*camera, [request.rect.width, request.rect.height])
                .map_err(|error| with_view_id(error, &request.id))?;
            let source = request.view_camera.as_mut().expect("已检查显式相机");
            source.camera = *camera;
            source.cut_revision = source.cut_revision.wrapping_add(1);
            return Ok(true);
        }
        if let CanvasCameraCommand::Navigate(frame) = command {
            frame
                .validate()
                .map_err(|reason| super::super::views::invalid(&request.id, reason))?;
        }
        let extent = [request.rect.width, request.rect.height];
        let entry = self.view_interactions.entry(request)?;
        let mask = entry.source.camera.cull_mask;
        let focus = |orbit: &mut OrbitCamera, ids| {
            super::super::framing::focus_with_mask_fitted(
                orbit,
                &self.scene_snapshot,
                &self.asset_snapshot,
                ids,
                mask,
                extent[0] as f32 / extent[1].max(1) as f32,
            )
        };
        let changed = match command {
            CanvasCameraCommand::FocusObject(id) => {
                focus(&mut entry.navigation.orbit, Some(std::slice::from_ref(id)))
            }
            CanvasCameraCommand::FocusObjects(ids) => {
                focus(&mut entry.navigation.orbit, Some(ids.as_slice()))
            }
            CanvasCameraCommand::FrameAll => focus(&mut entry.navigation.orbit, None),
            CanvasCameraCommand::StandardView(view) => entry.navigation.orbit.standard_view(*view),
            CanvasCameraCommand::FitStandardView(view) => {
                focus(&mut entry.navigation.orbit, None)
                    && entry.navigation.orbit.standard_view(*view)
            }
            CanvasCameraCommand::Navigate(frame) => entry.navigation.orbit.navigate(*frame, extent),
            CanvasCameraCommand::SetView(_) => unreachable!(),
        };
        if changed {
            let cancelled = entry.interaction.cancel();
            entry
                .pending_cancel
                .gizmo_interactions
                .extend(cancelled.gizmo_interactions);
            entry
                .pending_cancel
                .object_drag_interactions
                .extend(cancelled.object_drag_interactions);
            entry.navigation.refresh();
            entry.navigation.reset_gesture();
            entry.source.camera = entry.navigation.view.scene_camera();
            // 连续导航是普通运动，不能每帧假相机切换使TAA/Motion历史失效。
            if !matches!(command, CanvasCameraCommand::Navigate(_)) {
                entry.source.cut_revision = entry.source.cut_revision.wrapping_add(1);
            }
            request.view_camera = Some(entry.source);
        }
        Ok(changed)
    }
}
