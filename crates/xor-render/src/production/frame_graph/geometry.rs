//! 实际VB/IB的导入描述；访问范围保守包含整版页，不声称逐页精确访问。
use super::{
    compilation, CompiledProductionGraph, EnvironmentBatchGraphPlan, EnvironmentBatchScope,
    EnvironmentGraphState, MeshLodGraphState, OcclusionGraphState, ProductionGraphError,
    ProductionRendererConfig,
};
use crate::{AccessMode, RenderGraph, ResourceDesc, ResourceId, ResourceType};
use std::sync::Arc;

/// 同一获准页中两实际Buffer的descriptor字节容量；顶点64B，索引Uint32。
/// 它是图的纯描述，不携带GPU句柄，也不证明资源的Device来源或物理VRAM占用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeometryGraphPage {
    pub vertices: u64,
    pub indices: u64,
}

pub(super) fn validate(pages: &[GeometryGraphPage]) -> Result<(), ProductionGraphError> {
    if pages.len() > u32::MAX as usize
        || pages.iter().any(|page| {
            [page.vertices, page.indices]
                .into_iter()
                .any(|size| size < 4 || size % 4 != 0)
        })
    {
        return Err(ProductionGraphError::InvalidGraph(
            "实际几何页描述必须具有有效4B对齐容量".into(),
        ));
    }
    Ok(())
}

pub(super) fn import(
    graph: &mut RenderGraph,
    pages: &[GeometryGraphPage],
) -> Vec<(ResourceId, AccessMode)> {
    if pages.is_empty() {
        // 旧无设备描述入口不猜实际页；真实Scene入口始终传包含4B seed的获准目录。
        return Vec::new();
    }
    let mut inputs = Vec::with_capacity(pages.len() * 2);
    for (slot, page) in pages.iter().enumerate() {
        for (role, bytes) in [("vertices", page.vertices), ("indices", page.indices)] {
            let id = graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("scene_geometry_page_{slot}_{role}"),
                resource_type: ResourceType::Buffer,
                width: None,
                height: None,
                size: Some(bytes),
                transient: false,
            });
            inputs.push((id, AccessMode::Read));
        }
    }
    inputs
}

impl CompiledProductionGraph {
    /// 后端在共同准入后传入真实未来容量目录；Copy先于所有生产Pass，不虚构Upload Pass。
    pub fn compile_with_geometry(
        config: ProductionRendererConfig,
        environment: EnvironmentGraphState,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
        pages: Arc<[GeometryGraphPage]>,
    ) -> Result<Self, ProductionGraphError> {
        if matches!(environment, EnvironmentGraphState::Bounded { .. }) {
            return Err(ProductionGraphError::InvalidGraph(
                "分帧状态需要真实批访问计划".into(),
            ));
        }
        compilation::compile_batch_with_geometry(
            config,
            environment,
            None,
            occlusion,
            mesh_lod,
            pages,
        )
    }

    /// 环境的原版本/批次访问与几何实际导入共同编译，不改变源Copy的归属。
    pub fn compile_with_environment_batch_and_geometry(
        config: ProductionRendererConfig,
        plan: EnvironmentBatchGraphPlan,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
        pages: Arc<[GeometryGraphPage]>,
    ) -> Result<Self, ProductionGraphError> {
        plan.validate()?;
        let environment = EnvironmentGraphState::Bounded {
            active_version_id: plan.active_version_id,
            candidate_generation: plan.candidate_generation,
            batch_id: plan.batch_id,
            cook_required: plan.scope == EnvironmentBatchScope::Cook,
        };
        compilation::compile_batch_with_geometry(
            config,
            environment,
            Some(plan),
            occlusion,
            mesh_lod,
            pages,
        )
    }

    /// 容量图缓存只比较可信冷计划共享Arc；不能据此推断实际Buffer身份或Device来源。
    pub fn geometry_layout(&self) -> &Arc<[GeometryGraphPage]> {
        &self.geometry_pages
    }
}
