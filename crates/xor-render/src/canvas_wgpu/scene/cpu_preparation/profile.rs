//! 实际Context生成纯CPU资格；原primitive以一个Arc在worker和最终Renderer间共持。
use super::budget;
use crate::canvas_wgpu::scene::{
    mesh::PrimitiveMeshes,
    visibility::{self, IndirectIndexMode},
};
use crate::{
    canvas_scene::CanvasGizmoMode, canvas_wgpu::CanvasRenderError, canvas_world::CanvasWorldFrame,
    production::ProductionRendererConfig,
};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene) struct Owner {
    pub context: Arc<xor_gpu::GpuContext>,
    pub primitives: Arc<PrimitiveMeshes>,
    pub budget: crate::canvas_wgpu::resource_budget::ResourceBudget,
    pub _primitive_lease: crate::canvas_wgpu::resource_budget::ResourceLease,
}
/// opaque实际设备/质量/坐标资格。Clone仅借同primitive与quota，不创建PSO或银行。
#[derive(Clone)]
pub struct SceneCpuProfile {
    pub(in crate::canvas_wgpu::scene) owner: Arc<Owner>,
    pub(in crate::canvas_wgpu::scene) config: ProductionRendererConfig,
    pub(in crate::canvas_wgpu::scene) gizmo: CanvasGizmoMode,
    pub(in crate::canvas_wgpu::scene) world: CanvasWorldFrame,
    pub(in crate::canvas_wgpu::scene) storage: bool,
    pub(in crate::canvas_wgpu::scene) lod: bool,
    pub(in crate::canvas_wgpu::scene) indirect: IndirectIndexMode,
    pub(in crate::canvas_wgpu::scene) full_lightmap: bool,
    pub(in crate::canvas_wgpu::scene) max_buffer_size: u64,
}
impl SceneCpuProfile {
    /// 从真实Context读原能力helpers；只创建原纯primitive，不提前建Renderer/PSO/GPU资源。
    pub fn from_context(
        context: &Arc<xor_gpu::GpuContext>,
        config: ProductionRendererConfig,
        gizmo: CanvasGizmoMode,
        world: CanvasWorldFrame,
    ) -> Result<Self, CanvasRenderError> {
        Self::with_primitives(
            context,
            config,
            gizmo,
            world,
            Arc::new(PrimitiveMeshes::new()),
        )
    }
    pub(in crate::canvas_wgpu::scene) fn with_primitives(
        context: &Arc<xor_gpu::GpuContext>,
        config: ProductionRendererConfig,
        gizmo: CanvasGizmoMode,
        world: CanvasWorldFrame,
        primitives: Arc<PrimitiveMeshes>,
    ) -> Result<Self, CanvasRenderError> {
        context
            .ensure_available()
            .map_err(CanvasRenderError::GpuDeviceLost)?;
        super::super::SceneRenderer::validate_scene_table_seed(context.device(), config)?;
        let config = config.sanitized();
        let device = context.device();
        let storage = super::super::instance_binding::storage_instances(device);
        let visible = config.gpu_visibility && visibility::supported(device);
        let lod = config.gpu_mesh_lod
            && visible
            && visibility::lod::LodCapabilities::new(device).supported();
        let indirect =
            if config.gpu_multi_draw && context.supports_multi_draw_indexed_indirect() && visible {
                IndirectIndexMode::GlobalFirstInstance
            } else {
                IndirectIndexMode::PerDrawBase
            };
        let (budget, lease) = budget::initial(config.geometry_budget_bytes, &primitives)?;
        let capabilities = super::super::environment::EnvironmentCapabilities::new(
            device.limits(),
            device.features(),
        )
        .with_hdr_enabled(config.gpu_environment_ibl)
        .with_material_sampling(storage)
        .with_normal_statistics(
            config.specular_aa == crate::production::SpecularAaMode::GeometricAndTexture,
        );
        let limits = device.limits();
        Ok(Self {
            owner: Arc::new(Owner {
                context: context.clone(),
                primitives,
                budget,
                _primitive_lease: lease,
            }),
            config,
            gizmo,
            world,
            storage,
            lod,
            indirect,
            full_lightmap: capabilities.flavor()
                == super::super::environment::EnvironmentPipelineFlavor::FullBindings
                && limits.max_sampled_textures_per_shader_stage >= 32
                && limits.max_bindings_per_bind_group >= 41,
            max_buffer_size: limits.max_buffer_size,
        })
    }
    /// 此候选的请求工具模式，不由旧成功画面的模式推测。
    pub fn gizmo(&self) -> CanvasGizmoMode {
        self.gizmo
    }
    /// 真实浮动原点域。
    pub fn world_frame(&self) -> CanvasWorldFrame {
        self.world
    }
    /// 稳定轮询仅检查同真实scope与规范参数，不创建primitive。
    pub fn matches_context(
        &self,
        context: &Arc<xor_gpu::GpuContext>,
        config: ProductionRendererConfig,
        gizmo: CanvasGizmoMode,
        world: CanvasWorldFrame,
    ) -> bool {
        Arc::ptr_eq(context, &self.owner.context)
            && self.config == config.sanitized()
            && self.gizmo == gizmo
            && self.world == world
    }
    /// 原primitive/quota scope相同才可复用；数字revision不当内容证明。
    pub fn same_scope(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
            && self.config == other.config
            && self.gizmo == other.gizmo
            && self.world == other.world
    }
    /// 请求Gizmo/坐标变化只换纯参数，同Renderer仍借唯一primitive和联合quota。
    pub fn for_request(&self, gizmo: CanvasGizmoMode, world: CanvasWorldFrame) -> Self {
        let mut next = self.clone();
        next.gizmo = gizmo;
        next.world = world;
        next
    }
}
impl std::fmt::Debug for SceneCpuProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SceneCpuProfile")
            .field("storage", &self.storage)
            .field("lod", &self.lod)
            .field("gizmo", &self.gizmo)
            .field("world", &self.world)
            .finish_non_exhaustive()
    }
}
