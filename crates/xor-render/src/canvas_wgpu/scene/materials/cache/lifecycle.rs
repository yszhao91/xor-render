//! 材质缓存生命周期：首创、权威资产提交与重建绑定共享同一原始缓存。
use super::super::*;
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceBudget,
        scene::textures::{
            TextureDeviceProfile, TexturePlanMode, TexturePolicies, TextureUpdatePlan,
        },
        uploads::FrameUploads,
    },
    production::RenderAssetSnapshot,
};
impl MaterialGpuCache {
    /// 首次创建只消费已准入的四个默认纹理凭证，不能在此绕过预算预检。
    pub(in crate::canvas_wgpu::scene) fn new_admitted(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plan: &mut TextureUpdatePlan,
    ) -> Self {
        let leases = plan
            .take_fallback_leases()
            .expect("首创材质缓存必须已准入默认纹理组");
        Self {
            named: None,
            textures: TextureCache::new_admitted(device, queue, leases),
            materials: HashMap::new(),
            parameters: None,
            sampling: HashMap::new(),
            sampling_capacity: 0,
            terrain_matrix_capacity: 0,
            terrain_texture_capacity: 0,
            terrain_texture_count: 0,
            control_texture_graph: Default::default(),
            control_physical_graph: Default::default(),
            control_capacity: 0,
            control_count: 0,
            control_graph: Default::default(),
            coating_pending: false,
            specular_pending: false,
            glass_pending: false,
            layers_pending: false,
            lightmap_pending: false,
            layers: HashMap::new(),
            layers_graph: Default::default(),
            layers_layout: Default::default(),
            glass: HashMap::new(),
            glass_layout: std::sync::Arc::from([]),
            glass_graph: Default::default(),
            specular: HashMap::new(),
            specular_layout: std::sync::Arc::from([]),
            coating: HashMap::new(),
            coating_layout: std::sync::Arc::from([]),
            sampling_layout: std::sync::Arc::from([]),
        }
    }

    /// 普通修订或取消后的权威重建均先计划，再创建或修改任何纹理。
    pub(in crate::canvas_wgpu::scene) fn plan_assets(
        cache: Option<&Self>,
        assets: &RenderAssetSnapshot,
        profile: &TextureDeviceProfile,
        max_chunk: u64,
        mode: TexturePlanMode,
        budget: &ResourceBudget,
        policies: TexturePolicies,
    ) -> Result<TextureUpdatePlan, CanvasRenderError> {
        TextureCache::plan(
            cache.map(|cache| &cache.textures),
            assets,
            profile,
            max_chunk,
            mode,
            budget,
            policies,
        )
    }

    pub(in crate::canvas_wgpu::scene) fn synchronize_assets(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        assets: &RenderAssetSnapshot,
        plan: TextureUpdatePlan,
    ) {
        self.textures.commit(device, encoder, uploads, assets, plan);
        // 绑定键含作者坐标/采样器；纹理修订提交后，旧绑定与依赖仍必须一起失效。
        self.materials.clear();
        self.sampling_capacity = 0;
        self.terrain_matrix_capacity = 0;
        self.terrain_texture_capacity = 0;
        self.terrain_texture_count = 0;
        self.control_capacity = 0;
        self.control_count = 0;
        self.control_graph = Default::default();
        self.refresh_control_capacity();
        self.coating_pending = false;
        self.specular_pending = false;
        self.glass_pending = false;
        self.layers_pending = false;
        self.lightmap_pending = false;
        self.layers_graph = Default::default();
        self.layers_layout = Default::default();
        self.glass_layout = std::sync::Arc::from([]);
        self.glass_graph = Default::default();
        self.specular_layout = std::sync::Arc::from([]);
        self.coating_layout = std::sync::Arc::from([]);
        self.sampling_layout = std::sync::Arc::from([]);
    }

    /// 重建对象参数绑定，保留默认纹理组和旧资产，直到权威计划提交。
    pub(in crate::canvas_wgpu::scene) fn reset_bindings_for_rebuild(&mut self) {
        self.materials.clear();
        self.sampling_capacity = 0;
        self.terrain_matrix_capacity = 0;
        self.terrain_texture_capacity = 0;
        self.terrain_texture_count = 0;
        self.control_capacity = 0;
        self.control_count = 0;
        self.control_graph = Default::default();
        self.refresh_control_capacity();
        self.coating_pending = false;
        self.specular_pending = false;
        self.glass_pending = false;
        self.layers_pending = false;
        self.lightmap_pending = false;
        self.layers_graph = Default::default();
        self.layers_layout = Default::default();
        self.glass_layout = std::sync::Arc::from([]);
        self.glass_graph = Default::default();
        self.specular_layout = std::sync::Arc::from([]);
        self.coating_layout = std::sync::Arc::from([]);
        self.sampling_layout = std::sync::Arc::from([]);
        self.parameters = None;
    }
}
