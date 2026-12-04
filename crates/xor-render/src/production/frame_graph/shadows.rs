//! 已准入真实阴影族的D2描述和逐资源访问；不等同驱动驻留量。
use super::{
    CompiledProductionGraph, EnvironmentBatchGraphPlan, EnvironmentGraphState, GeometryGraphPage,
    MeshLodGraphState, OcclusionGraphState, ProductionGraphError, ProductionRendererConfig,
};
use crate::{RenderGraph, ResourceDesc, ResourceId, ResourceType};
use std::sync::Arc;

/// identity由后端原预算域的配对owner给出；图只描述访问，不代替GPU寿命守卫。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowGraphFamily {
    pub name: String,
    pub allocation_id: u64,
    pub resolution: u32,
    /// 同一个Depth32Float allocation的真实层数，非K张重复Texture。
    pub cascade_count: u32,
    pub logical_bytes: u64,
}

pub(super) fn validate(families: &[ShadowGraphFamily]) -> Result<(), ProductionGraphError> {
    let mut names = std::collections::HashSet::new();
    let mut allocations = std::collections::HashSet::new();
    if families.len() > 16
        || families.iter().any(|f| {
            f.name.is_empty()
                || f.allocation_id == 0
                || f.resolution == 0
                || !matches!(f.cascade_count, 1 | 2 | 4)
                || !names.insert(&f.name)
                || !allocations.insert(f.allocation_id)
                || u64::from(f.resolution)
                    .checked_mul(u64::from(f.resolution))
                    .and_then(|v| v.checked_mul(4))
                    .and_then(|v| v.checked_mul(u64::from(f.cascade_count)))
                    != Some(f.logical_bytes)
        })
    {
        return Err(ProductionGraphError::InvalidGraph(
            "阴影族必须是≤16个独立有效Depth32Float描述".into(),
        ));
    }
    Ok(())
}

pub(super) fn import(
    graph: &mut RenderGraph,
    families: &[ShadowGraphFamily],
    enabled: bool,
) -> Vec<ResourceId> {
    if families.is_empty() {
        // 旧无设备入口保留单图语义；关闭时对应实际持久1×1回退而非未写瞬时图。
        return vec![graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: "directional_shadow".into(),
            resource_type: ResourceType::DepthStencil,
            width: (!enabled).then_some(1),
            height: (!enabled).then_some(1),
            size: (!enabled).then_some(4),
            transient: enabled,
        })];
    }
    families
        .iter()
        .map(|f| {
            graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: f.name.clone(),
                resource_type: ResourceType::DepthStencil,
                width: Some(f.resolution),
                height: Some(f.resolution),
                size: Some(f.logical_bytes),
                transient: enabled,
            })
        })
        .collect()
}

impl CompiledProductionGraph {
    /// 真实后端联合资源入口；几何、阴影、环境和Compute均来自同一获准帧。
    #[allow(clippy::too_many_arguments)]
    pub fn compile_with_scene_resources(
        config: ProductionRendererConfig,
        environment: EnvironmentGraphState,
        batch: Option<EnvironmentBatchGraphPlan>,
        occlusion: OcclusionGraphState,
        mesh_lod: MeshLodGraphState,
        geometry: Arc<[GeometryGraphPage]>,
        shadows: Arc<[ShadowGraphFamily]>,
    ) -> Result<Self, ProductionGraphError> {
        Self::compile_with_material_resources(
            config,
            environment,
            batch,
            occlusion,
            mesh_lod,
            geometry,
            shadows,
            Arc::new(super::MaterialGraphLayout::default()),
        )
    }
    pub fn shadow_families(&self) -> &Arc<[ShadowGraphFamily]> {
        &self.shadow_families
    }
}

#[cfg(test)]
mod tests;
