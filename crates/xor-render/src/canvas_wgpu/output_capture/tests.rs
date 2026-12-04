//! 图目录验证只负责actual Copy子资源与容量；图像正确性由独立实际GPU合同。
use super::*;
use crate::production::{OutputCaptureGraphCopy, OutputCaptureGraphLayout, OutputCaptureGraphRole};
#[test]
fn professional_output_graph_requires_exact_non_overlapping_copy_ranges() {
    let copy = OutputCaptureGraphCopy {
        role: OutputCaptureGraphRole::Depth,
        source_allocation_id: 1,
        source_bytes: 24,
        source_extent: [3, 2],
        rect: [0, 0, 3, 2],
        mip_level: 0,
        array_layer: 0,
        buffer_offset: 0,
        bytes_per_row: 256,
        bytes_per_texel: 4,
    };
    let layout = OutputCaptureGraphLayout::new(2, 512, vec![copy.clone()]).unwrap();
    assert_eq!(layout.copies.len(), 1);
    let mut invalid = copy.clone();
    invalid.rect = [1, 0, 3, 2];
    assert!(OutputCaptureGraphLayout::new(2, 512, vec![invalid]).is_err());
    assert!(OutputCaptureGraphLayout::new(2, 511, vec![copy.clone()]).is_err());
    assert!(OutputCaptureGraphLayout::new(1, 512, vec![copy.clone()]).is_err());
    let mut second = copy.clone();
    second.role = OutputCaptureGraphRole::ObjectId;
    assert!(OutputCaptureGraphLayout::new(2, 1024, vec![copy, second]).is_err());
    assert_eq!(
        CanvasCaptureChannels::SDR.auxiliary_outputs(),
        crate::canvas::CanvasAuxiliaryOutputs::NONE
    );
}

/// 重建末置Copy时保留GI真实写入/采样，避免两个新增域互相覆盖。
#[test]
fn professional_output_graph_preserves_static_lightmap_producers() {
    use crate::production::{CompiledProductionGraph, ProductionPass, ProductionRendererConfig};
    use crate::production::{LightmapGraphLayout, LightmapGraphTexture};
    let config = ProductionRendererConfig::default();
    let texture = LightmapGraphTexture {
        allocation_id: 17,
        logical_bytes: 16,
        extent: [2, 1],
    };
    let graph = CompiledProductionGraph::compile(config)
        .unwrap()
        .with_lightmap_resources(
            config,
            std::sync::Arc::new(LightmapGraphLayout::new(vec![texture], vec![texture]).unwrap()),
        )
        .unwrap();
    let copy = OutputCaptureGraphCopy {
        role: OutputCaptureGraphRole::Sdr,
        source_allocation_id: 18,
        source_bytes: 24,
        source_extent: [3, 2],
        rect: [0, 0, 3, 2],
        mip_level: 0,
        array_layer: 0,
        buffer_offset: 0,
        bytes_per_row: 256,
        bytes_per_texel: 4,
    };
    let captured = graph
        .with_output_capture_resources(
            config,
            OutputCaptureGraphLayout::new(19, 512, vec![copy]).unwrap(),
        )
        .unwrap();
    let id = captured
        .graph()
        .resources()
        .find(|r| r.name == "static_lightmap_rgba16f_allocation_17")
        .unwrap()
        .id;
    assert!(captured
        .graph()
        .passes()
        .any(|p| p.outputs.iter().any(|(r, _)| *r == id)));
    assert!(captured
        .graph()
        .passes()
        .any(|p| p.inputs.iter().any(|(r, _)| *r == id)));
    assert_eq!(
        captured.passes().last(),
        Some(&ProductionPass::OutputCapture)
    );
}
