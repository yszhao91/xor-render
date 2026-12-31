//! 整帧联合帧图在最终scope/业务mutation之前固定；成功后只移交已编译结果。
mod compilation;
mod finish;
mod glass;
pub(in crate::canvas_wgpu) use finish::{FinalGraphInputs, GraphOwners};
mod reflection_probes;
mod shadow_csm;
mod temporal;
#[cfg(test)]
mod tests;
mod texture_streaming;
use super::{
    environment::EnvironmentPlannedGraph, EnvironmentFramePlan, SceneOcclusionPlan, SceneRenderer,
};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{
        CompiledProductionGraph, GeometryGraphPage, MeshLodGraphState, OcclusionGraphState,
        ProductionGraphError, ProductionRendererConfig,
    },
};

pub(in crate::canvas_wgpu) enum SceneFrameGraphPlan {
    NoRender,
    Reuse,
    Replace(Box<CompiledProductionGraph>),
}

#[cfg(test)]
fn compile_joint(
    current: &CompiledProductionGraph,
    config: ProductionRendererConfig,
    environment: EnvironmentPlannedGraph,
    occlusion: OcclusionGraphState,
) -> Result<SceneFrameGraphPlan, ProductionGraphError> {
    compile_joint_lod(
        current,
        config,
        environment,
        occlusion,
        MeshLodGraphState::Disabled,
        current.geometry_layout(),
    )
}

#[cfg(test)]
fn compile_joint_lod(
    current: &CompiledProductionGraph,
    config: ProductionRendererConfig,
    environment: EnvironmentPlannedGraph,
    occlusion: OcclusionGraphState,
    lod: MeshLodGraphState,
    geometry: &std::sync::Arc<[GeometryGraphPage]>,
) -> Result<SceneFrameGraphPlan, ProductionGraphError> {
    compilation::compile(
        current,
        config,
        environment,
        occlusion,
        lod,
        geometry,
        current.shadow_families().clone(),
        true,
        current.material_layout(),
    )
}

impl SceneRenderer {
    // 联合准入显式接收各域的未提交计划，避免用可变全局状态隐藏依赖。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::canvas_wgpu) fn plan_joint_frame_graph_with_lod(
        &self,
        environment: &EnvironmentFramePlan,
        probes: &super::EnvironmentProbePlan,
        occlusion: &SceneOcclusionPlan,
        lod: &super::SceneLodPlan,
        geometry: &std::sync::Arc<[GeometryGraphPage]>,
        shadows: &super::shadow_families::ShadowFamiliesPlan,
        casters: &super::SceneShadowCasterPlan,
        materials: &std::sync::Arc<crate::production::MaterialGraphLayout>,
        draw_count: &std::sync::Arc<crate::production::DrawCountGraphLayout>,
        auxiliary: &std::sync::Arc<crate::production::AuxiliaryGraphLayout>,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        self.plan_joint_graph_state(
            environment,
            probes,
            occlusion,
            lod.graph_state(),
            geometry,
            shadows,
            casters,
            materials,
            draw_count,
            auxiliary,
        )
    }

    // 各域所有者与拓扑必须在同一个只读准入点核对，参数保持各域的类型边界。
    #[allow(clippy::too_many_arguments)]
    fn plan_joint_graph_state(
        &self,
        environment: &EnvironmentFramePlan,
        probes: &super::EnvironmentProbePlan,
        occlusion: &SceneOcclusionPlan,
        lod: MeshLodGraphState,
        geometry: &std::sync::Arc<[GeometryGraphPage]>,
        shadows: &super::shadow_families::ShadowFamiliesPlan,
        casters: &super::SceneShadowCasterPlan,
        materials: &std::sync::Arc<crate::production::MaterialGraphLayout>,
        draw_count: &std::sync::Arc<crate::production::DrawCountGraphLayout>,
        auxiliary: &std::sync::Arc<crate::production::AuxiliaryGraphLayout>,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let environment = self.environment.planned_graph(
            environment,
            self.pipelines.environment_flavor,
            probes.packet_allocation_id(),
        )?;
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some() || lod == MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        let layouts = shadows.layout_key();
        let same_shadows = self.shadow_graph_layout == layouts
            && shadow_csm::owners_match(
                &self.shadow_csm_graph_owners,
                self.graph.shadow_csm_layout(),
            );
        let graph_shadows = if same_shadows {
            self.graph.shadow_families().clone()
        } else {
            layouts
                .iter()
                .map(|family| crate::production::ShadowGraphFamily {
                    name: format!("directional_shadow_{:?}", family.key),
                    allocation_id: family.lease.id(),
                    resolution: family.resolution,
                    cascade_count: family.cascade_count,
                    logical_bytes: family.logical_bytes,
                })
                .collect::<Vec<_>>()
                .into()
        };
        compilation::compile_with_draw_count(
            &self.graph,
            config,
            environment,
            self.planned_occlusion_graph_state(occlusion),
            lod,
            geometry,
            graph_shadows,
            same_shadows,
            materials,
            casters.graph_layout(),
            &shadow_csm::planned_layout(shadows, self.graph.shadow_csm_layout()),
            draw_count,
            auxiliary,
        )
        .map_err(|_| CanvasRenderError::InvalidEnvironment {
            reason: "本帧环境、可见性、几何与材质联合帧图无法在业务提交前获准",
        })
    }

    pub(in crate::canvas_wgpu) fn commit_frame_graph(&mut self, plan: SceneFrameGraphPlan) {
        if let SceneFrameGraphPlan::Replace(graph) = plan {
            self.graph = *graph;
            self.retain_screen_ao_graph_owner();
            self.shadow_graph_layout = self.shadow_families.layout_key();
            self.material_graph_layout = self.graph.material_layout().clone();
            self.shadow_csm_graph_owners = shadow_csm::retain_current_owners(
                &self.shadow_families,
                self.graph.shadow_csm_layout(),
            );
        }
    }
}
