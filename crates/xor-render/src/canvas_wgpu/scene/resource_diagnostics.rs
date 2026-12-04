//! 固定九原账本/64池记录的只读装配；不克隆任何GPU owner或lease。
use super::SceneRenderer;
use crate::canvas_wgpu::resource_budget::ResourceBudget;
use crate::production::{
    EncodedCapacityScope as S, FrameAttachmentPoolDiagnostics, RendererResourceSnapshot,
    ResourceBudgetDomain as D, ResourceBudgetSnapshot, ResourceGraphSnapshot,
    UploadResourceSnapshot,
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn resource_diagnostics(
        &self,
        uploads: UploadResourceSnapshot,
    ) -> RendererResourceSnapshot {
        let encoded = &self.diagnostics;
        let recorded = encoded.frame_index != 0;
        let row = |domain, budget: &ResourceBudget, current, scope| ResourceBudgetSnapshot {
            domain,
            live_charged_bytes: budget.used_bytes(),
            limit_bytes: budget.limit_bytes(),
            last_encoded_current_bytes: recorded.then_some(current),
            last_encoded_scope: scope,
        };
        let (environment_live, environment_limit) = self.environment.budget_usage();
        let (occlusion_live, occlusion_limit) = self.occlusion.budget_usage();
        let pool = self.target_pool.snapshot();
        let total = self.graph.passes().len();
        RendererResourceSnapshot {
            last_encoded_frame_index: recorded.then_some(encoded.frame_index),
            budgets: [
                row(
                    D::Geometry,
                    self.geometry_pages.budget(),
                    encoded.geometry_buffer_memory.current_capacity_bytes,
                    S::DomainCurrent,
                ),
                row(
                    D::SceneTables,
                    self.instance_buffers.resource_budget(),
                    encoded.scene_table_buffer_memory.current_capacity_bytes,
                    S::SceneTablesAndMaterialBindings,
                ),
                row(
                    D::Visibility,
                    &self.visibility_budget,
                    encoded.visibility_buffer_memory.current_capacity_bytes,
                    S::DomainCurrent,
                ),
                row(
                    D::MeshLod,
                    &self.lod_budget,
                    encoded.mesh_lod_buffer_memory.current_capacity_bytes,
                    S::DomainCurrent,
                ),
                row(
                    D::FrameTargets,
                    &self.target_budget,
                    encoded.frame_target_memory.current_capacity_bytes,
                    S::MainAuxiliaryShadowAndFrameUniforms,
                ),
                row(
                    D::MaterialTextures,
                    &self.resident_texture_budget,
                    encoded.resident_texture_memory.current_capacity_bytes,
                    S::DomainCurrent,
                ),
                row(
                    D::LocalLighting,
                    &self.local_lighting.budget,
                    encoded.local_lighting.tracked_current_capacity_bytes,
                    S::DomainCurrent,
                ),
                ResourceBudgetSnapshot {
                    domain: D::Occlusion,
                    live_charged_bytes: occlusion_live,
                    limit_bytes: occlusion_limit,
                    // 原M1/环境统计在NoRender也会刷新，不能借用未推进的frame_index。
                    last_encoded_current_bytes: None,
                    last_encoded_scope: S::UnassociatedDomainStats,
                },
                ResourceBudgetSnapshot {
                    domain: D::Environment,
                    live_charged_bytes: environment_live,
                    limit_bytes: environment_limit,
                    last_encoded_current_bytes: None,
                    last_encoded_scope: S::UnassociatedDomainStats,
                },
            ],
            uploads,
            attachment_pool: FrameAttachmentPoolDiagnostics {
                recorded: true,
                cached_textures: pool.cached_textures,
                idle_textures: pool.idle_textures,
                cached_bytes: pool.cached_bytes,
                idle_bytes: pool.idle_bytes,
                created_textures: pool.created_textures,
                reused_textures: pool.reused_textures,
                evicted_textures: pool.evicted_textures,
            },
            graph: ResourceGraphSnapshot {
                associated_encoded_frame_index: None,
                compiled_passes: self.graph.passes().iter().take(64).copied().collect(),
                total_compiled_passes: total as u64,
                truncated: total > 64,
            },
        }
    }
}
