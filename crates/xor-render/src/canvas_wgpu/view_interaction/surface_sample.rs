//! 同次view的显示原语见证；公共查询不改变选择、作者或场景。
use super::*;
use crate::canvas_scene::CanvasSurfaceSample;

impl WgpuCanvasRenderer {
    /// 原NDC线段插值的公开薄出口，保持CAD旧位算序；非法输入不夹值。
    pub fn interpolate_projected_surface_segment(
        endpoints: [[f32; 3]; 2],
        screen_fraction: f64,
    ) -> Option<[f32; 3]> {
        ViewCamera::interpolate_projected_segment(endpoints, screen_fraction)
    }

    /// 原最近Surface及实际显示三角接触证书。见证必须逐值重现同view的候选投影。
    /// true只说明与胜出可编辑显示三角同位，不授予其它owner或不可编辑前景资格。
    pub fn query_view_front_surface_sample_target(
        &self,
        request: &RenderCanvasRequest,
        projected: [f32; 3],
        sample: CanvasSurfaceSample,
        scene: Option<&CanvasSceneSnapshot>,
    ) -> Result<(CanvasInputOutcome, bool), CanvasRenderError> {
        let camera = self.request_camera(request)?;
        if request.profile == RenderCanvasProfile::Game
            || projected[..2].iter().any(|v| !(0.0..=1.0).contains(v))
            || camera.project_surface_sample(sample) != Some(projected)
        {
            return Err(super::super::views::invalid(
                &request.id,
                "Surface原语见证必须匹配同view的有限原投影",
            ));
        }
        Ok(super::super::interaction::front_surface_target_with_sample(
            camera,
            scene.unwrap_or(&self.scene_snapshot),
            [projected[0], projected[1]],
            request.rect.width as f32 / request.rect.height as f32,
            Some(sample),
        ))
    }
}
