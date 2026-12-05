//! 持久Scene状态；字段仅供同Scene域协作，聚合不承担资源或状态实现。
use super::{
    bounds, environment, gpu_timing, instance_buffers, instances, lighting_bindings,
    local_lighting, visibility, PostProcessor, PrimitiveMeshes, SceneLighting, SceneMesh,
    ScenePipelines,
};
use super::{materials::MaterialGpuCache, post::PostBindings, targets::FrameTargets};
use crate::production::{
    CompiledProductionGraph, ProductionFrameDiagnostics, ProductionRendererConfig,
};
use std::collections::HashMap;
pub(super) struct TargetBindings {
    pub(super) post: PostBindings,
    pub(super) temporal_color: bool,
    pub(super) author_color: bool,
    // 缓存绑定也是资源拥有者；票据仅引用账本，不持GPU对象，不重复收费。
    pub(super) _resource_leases: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
}

#[derive(Default)]
pub(super) struct SceneResourceUpdateStats {
    pub(super) mesh_rebuilt: bool,
    pub(super) lighting_updated: bool,
    pub(super) vertex_upload_bytes: u64,
    pub(super) index_upload_bytes: u64,
    pub(super) instance_upload_bytes: u64,
    pub(super) instance_records_updated: u32,
    pub(super) instance_write_calls: u32,
    pub(super) material_upload_bytes: u64,
    pub(super) material_sampling_upload_bytes: u64,
    pub(super) material_copy_bytes: u64,
    pub(super) material_write_calls: u32,
    pub(super) material_copy_commands: u32,
    pub(super) material_bindings_created: u32,
    pub(super) instance_buffer_update_cpu_ns: u64,
    pub(super) bounds_buffer_update_cpu_ns: u64,
    pub(super) buffer_reallocations: u32,
    pub(super) bounds_upload_bytes: u64,
    pub(super) bounds_rebuilt: bool,
    pub(super) bounds_objects_updated: u32,
    pub(super) bounds_nodes_visited: u32,
    pub(super) spatial: crate::production::SpatialFrameDiagnostics,
    pub(super) hlod: crate::production::hlod::HlodFrameDiagnostics,
    pub(super) preparation: crate::production::SceneCpuPreparationDiagnostics,
}

pub(in crate::canvas_wgpu) struct SceneRenderer {
    /// 图保留真实候选同票据；NoRender不释放仍被旧图使用的资源。
    pub(super) texture_streaming_graph_owners:
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub(super) program_budget: super::program_preparation::ProgramBudget,
    pub(super) occlusion: super::occlusion::OcclusionProducer,
    pub(super) occlusion_mesh_revision: u64,
    pub(super) occlusion_consumer: super::occlusion_consumer::OcclusionConsumerState,
    pub(super) visibility: Option<visibility::GpuVisibility>,
    /// camera与caster共同使用唯一原可见性账本，LOD取代camera目录也不另开额度。
    pub(super) visibility_budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    pub(super) shadow_casters_enabled: bool,
    pub(super) shadow_casters: Option<super::shadow_casters::GpuShadowCasters>,
    /// 固定10个caster PSO不随目录修订重编；不持任何目录Buffer或预算票据。
    pub(super) caster_program: Option<std::sync::Arc<super::shadow_casters::CasterProgram>>,
    #[cfg(test)]
    pub(super) test_fail_program_preparation: bool,
    #[cfg(test)]
    pub(super) test_fail_program_identity: bool,
    /// 只有本帧获准Render能继承producer读，NoRender失效当前目录。
    pub(super) shadow_casters_active: bool,
    pub(super) hlod: super::hlod::HlodState,
    pub(super) pipelines: ScenePipelines,
    pub(super) post: PostProcessor,
    pub(super) author_post: super::post::author::AuthorPostState,
    pub(super) temporal_aa: super::post::TemporalAaState,
    pub(super) glass: super::glass::GlassState,
    pub(super) screen_ao: super::screen_ao::ScreenAoState,
    pub(super) local_shadows: super::local_shadows::LocalShadowState,
    /// 图的Target/Visibility票据分域保存；同一数字ID不跨账本合并。
    pub(super) local_shadow_graph_owners: (
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
        Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    ),
    /// 图缓存保留实际 AO Uniform 的同版收费凭证。
    pub(super) screen_ao_graph_owner: Option<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub(super) temporal_reactive: super::temporal_reactive::TemporalReactiveState,
    pub(super) view_uniforms: super::view_uniforms::ViewUniforms,
    pub(super) uniform_bind_group: super::instance_binding::SceneBindGroup,
    /// 当前不可变几何页目录；实际VB/IB和配对票据由闭合owner共同管理。
    pub(super) geometry_pages: super::resources::geometry_pages::GeometryPages,
    pub(super) instance_buffers: instance_buffers::InstanceBuffers,
    pub(super) mesh: SceneMesh,
    pub(super) instance_cache: instances::PersistentInstances,
    pub(super) bounds: bounds::SceneBounds,
    pub(super) primitives: std::sync::Arc<PrimitiveMeshes>,
    pub(in crate::canvas_wgpu) cpu_preparation: super::cpu_preparation::SceneCpuState,
    pub(super) lighting: SceneLighting,
    pub(super) active_lights: u32,
    pub(super) local_lighting: local_lighting::LocalLightingState,
    pub(super) environment: environment::EnvironmentState,
    pub(super) lighting_bindings: Option<lighting_bindings::LightingBindings>,
    pub(super) moon_bindings: Option<super::pipeline::moon::MoonBindings>,
    pub(super) sky_bindings: Option<super::sky_bindings::SkyBindings>,
    pub(super) materials: Option<MaterialGpuCache>,
    pub(super) material_library: crate::production::CompiledMaterialLibrary,
    pub(super) asset_meshes: HashMap<String, crate::production::RenderMeshAsset>,
    pub(super) accepted_lod_chains: Vec<crate::production::RenderMeshLodChain>,
    pub(super) resolved_mesh_lods: super::mesh::ResolvedMeshLods,
    /// Root以实际config+Device能力决定，不由作者链出现与否偷偷启用。
    pub(super) lod_enabled: bool,
    /// 构造时冻结，与Compute Args和bases目录同一版本；原始Device入口只用旧模式。
    pub(super) indirect_index_mode: visibility::IndirectIndexMode,
    /// 仅真实共享Context可准入；raw Device保持原固定命令路线。
    pub(super) draw_count_limit: Option<std::num::NonZeroU32>,
    /// 固定程序按真实Context惰性复用；各版source、七Buffer和绑定仍独立。
    pub(super) draw_count_program_cache: Option<super::draw_count::DrawCountProgramCache>,
    /// 本帧独立有效域；NoRender保留收费owner但不编码或读取Count。
    pub(super) draw_count_active_views: [bool; super::MAX_VIEWPORTS],
    pub(super) lod: Option<visibility::lod::LodVisibility>,
    pub(super) lod_budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    pub(super) terrain_programs: Option<std::sync::Arc<super::terrain::TerrainPrograms>>,
    pub(super) asset_controls: HashMap<String, crate::production::RenderTerrainControlAsset>,
    pub(super) asset_terrains: HashMap<String, crate::production::RenderTerrainGridAsset>,
    pub(super) lod_pipelines: Option<visibility::lod::LodPipelines>,
    /// 仅当前获准帧有效；未提交帧不凭旧selected目录跳过重编码。
    pub(super) lod_active_views: [bool; super::MAX_VIEWPORTS],
    pub(super) lod_view_history: visibility::lod::LodViewHistory,
    pub(super) targets: Option<FrameTargets>,
    pub(super) target_pool: super::targets::AttachmentPool,
    pub(super) surface_outputs: super::surface_outputs::SurfaceOutputState,
    /// 提交封套才发布不可变前姿态；候选和NoRender不得冒充已提交历史。
    pub(super) particles: super::particles::ParticleState,
    pub(super) temporal: super::temporal::TemporalState,
    pub(super) skinning: super::skinning::SkinningState,
    pub(super) wind: super::wind::state::WindState,
    /// 图中颜色七域持同版实际票据；NoRender保留，换图后旧GPU读者独立持有。
    pub(super) temporal_color_graph_owners: Vec<crate::canvas_wgpu::resource_budget::ResourceLease>,
    pub(super) surface_identity: Option<super::surface_outputs::SourceIdentityBuffer>,
    pub(super) target_budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    pub(super) resident_texture_budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    pub(super) target_bindings: Option<TargetBindings>,
    pub(super) shadow_sampler: wgpu::Sampler,
    pub(super) shadow_families: super::shadow_families::ShadowFamilyState,
    /// 本帧Scope前获准的唯一CSM矩阵；caster、光栅与FS不另行重算。
    pub(super) shadow_geometry: super::shadow_cascades::FrameShadowGeometryPlan,
    /// 图缓存始终保留比较所依赖的原分配凭证，不缓存裸allocation身份。
    pub(super) shadow_graph_layout: std::sync::Arc<[super::shadow_families::ShadowFamilyLayout]>,
    /// 已提交的静态阴影签名；未提交帧的候选仅暂存在当前SceneRenderer。
    pub(super) shadow_cache_owner: std::sync::Arc<super::shadow_cache::ShadowCacheOwner>,
    pub(super) shadow_cache_frame: Option<super::shadow_cache::ShadowCacheFrame>,
    pub(super) pending_shadow_cache: Option<super::shadow_cache::ShadowCacheCandidate>,
    /// 图缓存保留实际Uniform和配对票据，旧版本仍沿同一target账本收费。
    pub(super) shadow_csm_graph_owners:
        Option<[super::shadow_cascades::uniforms::ShadowUniformBindingSnapshot; 2]>,
    pub(super) graph: CompiledProductionGraph,
    /// 仅图commit发布的材质语义缓存；不替代Texture/BG/Uniform配对lease。
    pub(super) material_graph_layout: std::sync::Arc<crate::production::MaterialGraphLayout>,
    pub(super) config: ProductionRendererConfig,
    pub(super) accepted_material_texture_residency:
        crate::production::MaterialTextureResidencyPolicy,
    pub(super) accepted_material_texture_encoding: crate::production::MaterialTextureEncodingPolicy,
    pub(super) diagnostics: ProductionFrameDiagnostics,
    pub(super) pending_resource_updates: SceneResourceUpdateStats,
    pub(super) gpu_timer: gpu_timing::GpuFrameTimer,
    pub(super) upload_gpu_timer: gpu_timing::GpuFrameTimer,
    pub(super) upload_timing_index: u64,
}

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn diagnostics(&self) -> &ProductionFrameDiagnostics {
        &self.diagnostics
    }
}
