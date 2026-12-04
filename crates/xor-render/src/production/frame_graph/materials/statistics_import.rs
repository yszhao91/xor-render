//! 真实统计目录只列主图/Surface读取，ShadowMask/M1不冒认统计纹理消费者。
use super::MaterialGraphLayout;
use crate::{AccessMode, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(super) fn import(
    graph: &mut RenderGraph,
    layout: &MaterialGraphLayout,
) -> Vec<(ResourceId, AccessMode)> {
    let mut reads = Vec::new();
    for (slot, stat) in layout.normal_statistics.iter().enumerate() {
        for plane in 0..2 {
            let id = graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!(
                    "normal_moment_{slot}_plane{plane}_{}_r{}_first{}_mips{}_Rgba16Float_{:02x?}",
                    stat.texture_key,
                    stat.texture_revision,
                    stat.first_source_mip,
                    stat.mip_count,
                    stat.moments_digest
                ),
                resource_type: ResourceType::Texture,
                width: Some(stat.extent[0]),
                height: Some(stat.extent[1]),
                size: stat.logical_plane_bytes(),
                transient: false,
            });
            reads.push((id, AccessMode::Read));
        }
    }
    if layout.normal_statistics_bank {
        for plane in 0..2 {
            let id = graph.create_resource(ResourceDesc {
                id: ResourceId::new(0),
                name: format!("normal_moment_absent_bank_plane{plane}_Rgba16Float"),
                resource_type: ResourceType::Texture,
                width: Some(1),
                height: Some(1),
                size: Some(8),
                transient: false,
            });
            reads.push((id, AccessMode::Read));
        }
    }
    reads
}
