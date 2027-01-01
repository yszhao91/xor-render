//! 与刚体previous同一提交者的不可变HDR颜色历史；不另建participant或Scene权威。
mod abi;
mod bindings;
mod budget;
mod capture;
mod integration;
mod owner;
mod participant;
mod transport;
pub(in crate::canvas_wgpu::scene) use transport::enabled as cloud_reconstruction;
mod plan;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu::scene) use bindings::TemporalColorBindingsSnapshot;
pub(super) use capture::encode as encode_color_capture;
pub(super) use owner::{ColorCandidate, ColorSnapshot};
pub(super) use participant::prepare as prepare_color;
pub(super) use plan::TemporalColorPlan;

/// 来自同次未来冷/稀疏计划的颜色修订摘要，不能逐帧遍历或hash全部资产。
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct TemporalColorInputs {
    pub host_extent: [u32; 2],
    pub shading_changed: bool,
    pub cloud: Option<CloudHistory>,
}

/// 与当前视图同票提交的世界米制相位，撤销帧不会影响下次重投影。
#[derive(Debug, Clone, Copy)]
pub(in crate::canvas_wgpu) struct CloudHistory {
    pub eye_m: [f32; 3],
    pub layer: [f32; 4],
    pub phase_m: [f32; 2],
    pub flash: f32,
    pub sun: [f32; 3],
    pub surface: [f32; 4],
    pub steps: u8,
}

impl super::super::SceneRenderer {
    /// 单透视视图与完整投影矩形才可复用候选，裁切、正交、多视图保持逐像素积分。
    pub(in crate::canvas_wgpu) fn cloud_history(
        &self,
        env: &crate::canvas_scene::CanvasSceneEnvironment,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        seconds: f64,
    ) -> Option<CloudHistory> {
        use crate::{
            canvas::RenderCanvasProfile, canvas_scene::EnvironmentMode, production::DebugViewMode,
        };
        let [view] = views.views() else { return None };
        if !view.temporal_aa
            || view.camera.is_orthographic()
            || !matches!(
                view.profile,
                RenderCanvasProfile::Game | RenderCanvasProfile::Scene3D
            )
            || view.rect != views.requests()[0].rect
            || self.config.debug_view != DebugViewMode::Lit
            || env.mode == EnvironmentMode::Disabled
        {
            return None;
        }
        let sky = env.atmosphere.as_ref()?;
        if sky.cloud_coverage * sky.cloud_density <= 0. {
            return None;
        }
        let eye = view.camera.eye();
        Some(CloudHistory {
            eye_m: [eye.x, eye.y, eye.z],
            layer: [
                sky.cloud_base_height_m as f32,
                sky.cloud_thickness_m,
                sky.cloud_coverage,
                sky.cloud_density,
            ],
            phase_m: super::super::view_params::atmosphere::cloud_phase(sky, seconds),
            flash: sky.lightning_flash,
            sun: sky.sun_direction_world,
            surface: [sky.rain, sky.wetness, sky.snow_cover, sky.dust_cover],
            steps: sky.cloud_view_steps,
        })
    }
}
