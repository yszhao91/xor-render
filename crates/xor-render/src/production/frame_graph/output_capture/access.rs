use super::{OutputCaptureGraphLayout, OutputCaptureGraphRole};
use crate::production::frame_graph::{
    self as fg, CompiledProductionGraph, ProductionGraphError, ProductionPass,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceDesc, ResourceId, ResourceType};
pub(super) fn extend(
    mut g: RenderGraph,
    mut m: Vec<(PassId, ProductionPass)>,
    source: &CompiledProductionGraph,
    layout: &OutputCaptureGraphLayout,
) -> Result<(RenderGraph, Vec<(PassId, ProductionPass)>), ProductionGraphError> {
    let mut reads = Vec::new();
    for copy in &layout.copies {
        let name = match copy.role {
            OutputCaptureGraphRole::Sdr => "canvas_output".to_string(),
            OutputCaptureGraphRole::LinearHdr if source.final_resources.scene_post.enabled() => {
                let output = source
                    .final_resources
                    .scene_post
                    .output()
                    .expect("已核Post输出目录");
                if output.allocation_id != copy.source_allocation_id {
                    return Err(ProductionGraphError::InvalidGraph(
                        "HDR捕获必须与当前ScenePost producer同allocation".into(),
                    ));
                }
                format!("scene_post_hdr_{}", copy.source_allocation_id)
            }
            OutputCaptureGraphRole::LinearHdr if source.temporal_color.enabled() => format!(
                "temporal_color_candidate_color_{}",
                copy.source_allocation_id
            ),
            OutputCaptureGraphRole::LinearHdr => {
                let allocated = format!("hdr_scene_allocation_{}", copy.source_allocation_id);
                if g.resources().any(|r| r.name == allocated) {
                    allocated
                } else {
                    "hdr_scene".to_string()
                }
            }
            role => {
                let expected = match role {
                    OutputCaptureGraphRole::Depth => fg::AuxiliaryGraphRole::Depth,
                    OutputCaptureGraphRole::NormalRoughness => {
                        fg::AuxiliaryGraphRole::NormalRoughness
                    }
                    OutputCaptureGraphRole::ObjectId => fg::AuxiliaryGraphRole::ObjectId,
                    _ => unreachable!(),
                };
                let a = source
                    .auxiliary_outputs
                    .accesses()
                    .iter()
                    .find(|a| {
                        a.role == expected && a.texture.allocation_id == copy.source_allocation_id
                    })
                    .ok_or_else(|| {
                        ProductionGraphError::InvalidGraph(
                            "输出读源不是本帧实际辅助解析owner".into(),
                        )
                    })?;
                fg::auxiliary::access::resource_name(a)
            }
        };
        let id = g
            .resources()
            .find(|r| r.name == name)
            .map(|r| r.id)
            .ok_or_else(|| {
                ProductionGraphError::InvalidGraph(format!("输出producer缺失：{name}"))
            })?;

        // 原HDR/外部SDR语义目录在此补真正owner容量；不是生成新的alias ResourceId。
        if !g.complete_texture_descriptor(id, copy.source_extent, copy.source_bytes) {
            return Err(ProductionGraphError::InvalidGraph(
                "捕获不能改写原实际附件容量".into(),
            ));
        }
        reads.push((id, AccessMode::Read));
    }
    let dst = g.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: format!("output_readback_target_{}", layout.buffer_allocation_id),
        resource_type: ResourceType::Buffer,
        width: None,
        height: None,
        size: Some(layout.buffer_bytes),
        transient: false,
    });
    fg::assembly::add_pass(
        &mut g,
        &mut m,
        ProductionPass::OutputCapture,
        reads,
        vec![(dst, AccessMode::Write)],
    );
    Ok((g, m))
}
