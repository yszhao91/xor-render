//! 原Surface遍历的只读几何参考入口；不改变普通选择/写权限政策。
use super::*;
use crate::canvas_scene::CanvasSurfaceSample;
impl WgpuCanvasRenderer {
    /// 同事件可见Surface候选，允许不可编辑来源用于参考；点仍需领域原生精化。
    pub fn query_view_front_surface_reference(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<CanvasInputOutcome, CanvasRenderError> {
        self.query_view_front_surface_reference_sample(request, pointer, None, scene)
            .map(|v| v.0)
    }
    /// 与普通Surface样本共用原窄相；readonly只影响权限，不绕过覆盖/可见/形变准入。
    pub fn query_view_front_surface_reference_sample(
        &self,
        request: &RenderCanvasRequest,
        pointer: [f32; 2],
        sample: Option<CanvasSurfaceSample>,
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<(CanvasInputOutcome, bool), CanvasRenderError> {
        if request.profile == RenderCanvasProfile::Game
            || request.rect.width == 0
            || request.rect.height == 0
            || pointer
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: request.id.clone(),
                reason: "参考取点需要有限真实视口与屏幕坐标",
            });
        }
        Ok(
            super::super::interaction::front_surface_target_with_reference(
                self.request_camera(request)?,
                scene.unwrap_or(&self.scene_snapshot),
                pointer,
                request.rect.width as f32 / request.rect.height as f32,
                sample,
                true,
                // asset_snapshot尚待原GPU事务接受时，不混用旧索引解释新来源。
                (!self.assets_dirty).then(|| self.scene.reference_mesh_query()),
            ),
        )
    }
}
