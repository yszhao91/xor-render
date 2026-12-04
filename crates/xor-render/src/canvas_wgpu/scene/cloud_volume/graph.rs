//! 物理只读分配与同帧图一并安装；在途读取者通过原组0租约保住旧版本。
use super::{CloudPlan, SceneRenderer};
use crate::canvas_wgpu::{scene::SceneFrameGraphPlan, CanvasRenderError};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_weather_graph(
        &self,
        plan: SceneFrameGraphPlan,
        cloud: &CloudPlan,
        shelter: &super::super::shelter::ShelterPlan,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(g) => g,
        };
        let id = match cloud {
            CloudPlan::Reuse => self.pipelines.cloud_volume.as_ref().map(|v| v.lease.id()),
            CloudPlan::Clear => None,
            CloudPlan::Install { lease, .. } => Some(lease.id()),
        };
        let region = shelter.allocation(&self.pipelines);
        if current.cloud_volume_allocation() == id && current.shelter_allocation() == region {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        let graph = current
            .clone()
            .with_weather_buffers(config, id, region)
            .map_err(|_| CanvasRenderError::InvalidEnvironment {
                reason: "天气存储图读取准入失败",
            })?;
        Ok(SceneFrameGraphPlan::Replace(Box::new(graph)))
    }
}
