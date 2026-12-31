//! 真实未来材质描述入口；旧无设备API保持空材质目录兼容。
use super::MaterialGraphLayout;
use crate::production::frame_graph::{
    CompiledProductionGraph, EnvironmentBatchGraphPlan, EnvironmentGraphState, GeometryGraphPage,
    MeshLodGraphState, OcclusionGraphState, ProductionGraphError, ProductionRendererConfig,
    ShadowGraphFamily,
};
use std::sync::Arc;

impl CompiledProductionGraph {
    /// 从已提交实际layout重建同一访问图供GPU专项核对；不创建资源或替换正式执行图。
    #[cfg(all(test, feature = "wgpu-backend"))]
    pub(crate) fn test_material_access_graph(
        &self,
        config: ProductionRendererConfig,
    ) -> Result<crate::RenderGraph, ProductionGraphError> {
        self.rebuild_resources(config).map(|(graph, _)| graph)
    }
    /// 各资源目录来自同次联合准入；Copy在生产Pass前，不构造模拟UploadPass。
    #[allow(clippy::too_many_arguments)]
    pub fn compile_with_material_resources(
        config: ProductionRendererConfig,
        environment: EnvironmentGraphState,
        batch: Option<EnvironmentBatchGraphPlan>,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
        geometry: Arc<[GeometryGraphPage]>,
        shadows: Arc<[ShadowGraphFamily]>,
        materials: Arc<MaterialGraphLayout>,
    ) -> Result<Self, ProductionGraphError> {
        Self {
            environment,
            environment_batch: batch,
            occlusion,
            mesh_lod,
            geometry_pages: geometry,
            shadow_families: shadows,
            materials,
            ..super::super::empty::graph()
        }
        .compile_inputs(config)
    }

    /// 纯语义拓扑身份；不能通过同Arc推断当前与恢复后的GPU分配owner相同。
    pub fn material_layout(&self) -> &Arc<MaterialGraphLayout> {
        &self.materials
    }
}
