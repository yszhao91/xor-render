//! 独立字段借用允许上传池守卫存活时更新场景，不复制权威快照。
use crate::{
    canvas_scene::{CanvasDisplayStyle, CanvasGizmoMode, CanvasSceneSnapshot},
    canvas_wgpu::scene::SceneRenderer,
    production::RenderAssetSnapshot,
};
use std::collections::HashSet;

pub(super) struct SceneFrame<'a> {
    /// 借原工厂身份；旧裸 Device 入口为 None，不伪造设备失效验证。
    pub source_context: Option<&'a xor_gpu::GpuContext>,
    pub renderer: &'a mut SceneRenderer,
    pub shelter: crate::canvas_wgpu::scene::shelter::ShelterPlan,
    pub cloud_volume: crate::canvas_wgpu::scene::cloud_volume::CloudPlan,
    pub assets: &'a RenderAssetSnapshot,
    pub snapshot: &'a CanvasSceneSnapshot,
    pub gizmo_mode: CanvasGizmoMode,
    pub display_style: CanvasDisplayStyle,
    pub scene_dirty: &'a mut bool,
    pub lighting_dirty: &'a mut bool,
    pub temporal_shading_dirty: &'a mut bool,
    pub assets_dirty: &'a mut bool,
    pub texture_residency_dirty: &'a mut bool,
    pub environment_source_dirty: &'a mut bool,
    pub environment_params_dirty: &'a mut bool,
    pub pending_instances: &'a mut HashSet<usize>,
    /// 当前编码框架随候选冻结，不从后来的renderer原点猜历史有效性。
    pub world_frame: crate::canvas_world::CanvasWorldFrame,
    /// 仅闭合Context的真实downlevel授权，不能由adapter最大limits推断。
    pub temporal_vertex_storage: bool,
    /// 原作者f32/f64源的冷派生值；相机/选择/重定位不制造第二proof。
    pub lightmap_source: Option<xor_asset::LightmapBakeSourceProof>,
    /// 原宿主唯一时间；风和粒子共同借用，编码器绝不自行推进。
    pub simulation_time_seconds: f64,
}

impl SceneFrame<'_> {
    /// 异步程序候选完成后、身份与资源发布前复核同源设备；原错误先由调用方传播。
    pub(super) fn ensure_source_available(
        &self,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        if let Some(context) = self.source_context {
            context
                .ensure_available()
                .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
        }
        Ok(())
    }

    /// 空视图只确认场景恢复；环境仍须等待下一实际绘制完成其独立重建。
    pub(super) fn acknowledge_environment(
        &mut self,
        has_renderable_views: bool,
        authoritative_rebuild: bool,
    ) {
        if has_renderable_views {
            *self.environment_source_dirty = !self.renderer.environment_source_accepted();
            *self.environment_params_dirty = false;
        } else if authoritative_rebuild {
            // 上一实际encode可能已清dirty，但宿主取消后源和参数仍需重新建立。
            *self.environment_source_dirty = true;
            *self.environment_params_dirty = true;
        }
    }
}
