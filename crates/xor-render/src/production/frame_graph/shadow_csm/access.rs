//! Raster只读取CSM/selector，HDR只读取CSM，不伪造采样中的array写依赖。
use super::{ShadowCsmGraphBuffer, ShadowCsmGraphLayout};
use crate::{AccessMode, RenderGraph, ResourceDesc, ResourceId, ResourceType};
#[derive(Default)]
pub(in crate::production::frame_graph) struct CsmInputs {
    pub raster: Vec<(ResourceId, AccessMode)>,
    pub lighting: Vec<(ResourceId, AccessMode)>,
}
pub(in crate::production::frame_graph) fn import(
    graph: &mut RenderGraph,
    csm: &ShadowCsmGraphLayout,
) -> CsmInputs {
    if !csm.enabled() {
        return CsmInputs::default();
    }
    let mut create = |role: &str, b: &ShadowCsmGraphBuffer| {
        graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: format!("shadow_csm_{role}_{}", b.allocation_id),
            resource_type: ResourceType::Buffer,
            width: None,
            height: None,
            size: Some(b.logical_bytes),
            transient: false,
        })
    };
    let params = create("params", csm.params.as_ref().expect("CSM已验证参数owner"));
    let selector = create(
        "selectors",
        csm.selectors.as_ref().expect("CSM已验证selector owner"),
    );
    CsmInputs {
        raster: vec![(params, AccessMode::Read), (selector, AccessMode::Read)],
        lighting: vec![(params, AccessMode::Read)],
    }
}
