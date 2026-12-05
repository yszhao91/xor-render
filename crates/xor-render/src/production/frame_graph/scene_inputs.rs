//! 只读场景输入实际物理资源与前向/阴影消费者共用的图连接。
#[cfg(feature = "wgpu-backend")]
impl super::CompiledProductionGraph {
    pub(crate) fn cloud_volume_allocation(&self) -> Option<u64> {
        self.cloud_volume
    }
    pub(crate) fn shelter_allocation(&self) -> Option<(u64, u64)> {
        self.shelter
    }
    pub(crate) fn with_weather_buffers(
        mut self,
        config: crate::production::ProductionRendererConfig,
        allocation: Option<u64>,
        shelter: Option<(u64, u64)>,
    ) -> Result<Self, super::ProductionGraphError> {
        self.cloud_volume = allocation;
        self.shelter = shelter;
        let lightmaps = self.lightmaps.clone();
        self.with_lightmap_resources(config, lightmaps)
    }
}

use crate::production::frame_graph::{
    assembly::add_pass, ProductionGraphError, ProductionPass as K,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(in crate::production::frame_graph) fn extend(
    old: RenderGraph,
    mapped: Vec<(PassId, K)>,
    layout: Option<super::WindGraphBuffer>,
    cloud: Option<u64>,
    shelter: Option<(u64, u64)>,
) -> Result<(RenderGraph, Vec<(PassId, K)>), ProductionGraphError> {
    if layout.is_none() && cloud.is_none() && shelter.is_none() {
        return Ok((old, mapped));
    }
    let mut graph = RenderGraph::new();
    let mut ids = std::collections::HashMap::new();
    let mut resources = old.resources().cloned().collect::<Vec<_>>();
    resources.sort_by_key(|r| r.id.0);
    for r in resources {
        ids.insert(r.id, graph.create_resource(r));
    }
    let shelter = shelter.map(|(id, bytes)| {
        graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!("weather_shelter_{id}"),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(bytes),
            transient: false,
        })
    });
    let cloud = cloud.map(|id| {
        graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!("cloud_formation_rgba8_{id}"),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(crate::production::CLOUD_FORMATION_BYTES),
            transient: false,
        })
    });
    let wind = layout.map(|b| {
        graph.create_resource(ResourceDesc {
            id: ResourceId(0),
            name: format!("wind_submitted_uniform_{}", b.allocation_id),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(b.logical_bytes),
            transient: false,
        })
    });
    let mut passes = old.passes().collect::<Vec<_>>();
    passes.sort_by_key(|p| p.id.0);
    let mut out = Vec::new();
    for p in passes {
        let kind = mapped
            .iter()
            .find_map(|(id, k)| (*id == p.id).then_some(*k))
            .ok_or(ProductionGraphError::UnknownPass(p.id))?;
        let mut reads = p
            .inputs
            .iter()
            .map(|(r, a)| (ids[r], *a))
            .collect::<Vec<_>>();
        if let Some(id) = cloud.filter(|_| {
            matches!(
                kind,
                K::HdrForward | K::GlassForward | K::HdrCoverageTransparent
            )
        }) {
            reads.push((id, AccessMode::Read));
        }
        if let Some(id) = shelter.filter(|_| {
            matches!(
                kind,
                K::HdrForward
                    | K::GlassForward
                    | K::HdrCoverageTransparent
                    | K::ScreenSurface
                    | K::TemporalReactive
            )
        }) {
            reads.push((id, AccessMode::Read));
        }
        if let Some(wind) = wind.filter(|_| {
            matches!(
                kind,
                K::ShadowMap
                    | K::LocalShadowMap
                    | K::HdrForward
                    | K::GlassForward
                    | K::HdrCoverageTransparent
                    | K::ScreenSurface
                    | K::TemporalReactive
            )
        }) {
            reads.push((wind, AccessMode::Read));
        }
        let writes = p.outputs.iter().map(|(r, a)| (ids[r], *a)).collect();
        add_pass(&mut graph, &mut out, kind, reads, writes);
    }
    Ok((graph, out))
}
