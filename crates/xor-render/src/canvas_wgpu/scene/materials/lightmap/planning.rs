//! 同权威source证明只在实际发布推进；选择/相机Clean沿原快路径，不重新扫描接收对象。
use super::LightmapReceiverPlan;
use crate::{
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{CanvasRenderError, scene::SceneRenderer, views::FrameViewsPlan},
    production::RenderAssetSnapshot,
};
#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu) struct LightmapSceneInputs<'a> {
    pub assets: &'a RenderAssetSnapshot,
    pub source: Option<xor_asset::LightmapBakeSourceProof>,
    pub views: &'a FrameViewsPlan,
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn lightmap_source_changed(
        &self,
        inputs: LightmapSceneInputs<'_>,
    ) -> bool {
        if !inputs.views.has_renderable_views() {
            return false;
        }
        let non_cad = inputs
            .views
            .views()
            .iter()
            .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad);
        self.materials.as_ref().is_some_and(|m| {
            m.textures.lightmaps.pending_qualification
                || (m.textures.lightmaps.published
                    && (m.textures.lightmaps.published_source != inputs.source
                        || (m.textures.lightmaps.stats.requested != 0
                            && m.textures.lightmaps.published_non_cad != non_cad)))
        })
    }
    pub(in crate::canvas_wgpu::scene) fn plan_lightmap_receivers(
        &self,
        device: &wgpu::Device,
        scene: &CanvasSceneSnapshot,
        inputs: LightmapSceneInputs<'_>,
    ) -> Result<LightmapReceiverPlan, CanvasRenderError> {
        let l = device.limits();
        let non_cad = inputs
            .views
            .views()
            .iter()
            .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad);
        let full = self.pipelines.environment_flavor
            == crate::canvas_wgpu::scene::environment::EnvironmentPipelineFlavor::FullBindings
            && l.max_sampled_textures_per_shader_stage >= 32
            && l.max_bindings_per_bind_group >= 41
            && non_cad;
        let mut plan = LightmapReceiverPlan::new_with_lods(
            scene,
            inputs.assets,
            inputs.source,
            full,
            self.lod_enabled,
        )?;
        plan.non_cad = non_cad;
        Ok(plan)
    }
    pub(in crate::canvas_wgpu) fn publish_lightmap_qualification(
        &mut self,
        plan: Option<LightmapReceiverPlan>,
        source: Option<xor_asset::LightmapBakeSourceProof>,
        rendered: bool,
    ) {
        let Some(plan) = plan else {
            return;
        };
        let cache = &mut self
            .materials
            .as_mut()
            .expect("材质seed先发布")
            .textures
            .lightmaps;
        cache.pending_qualification = !rendered;
        if rendered {
            cache.published_source = source;
            cache.published = true;
            cache.published_non_cad = plan.non_cad;
            cache.stats = plan.stats;
        } else {
            cache.stats.pending = plan.stats.requested;
        }
    }
}

impl super::super::MaterialGpuCache {
    /// 唯一材质owner给执行诊断的只读资格。
    pub(in crate::canvas_wgpu::scene) fn lightmap_stats(
        &self,
    ) -> crate::production::LightmapFrameDiagnostics {
        self.textures.lightmaps.stats
    }
}
