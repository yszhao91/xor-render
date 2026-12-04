//! 同账本身份/精确NPOT字节与真实阶段先后；关闭时原图不变。
use super::*;
use crate::production::frame_graph::{
    AuxiliaryGraphFormat as F, AuxiliaryGraphTexture as T, CompiledProductionGraph,
    ProductionPass as P,
};
#[test]
fn e78_glass_graph_requires_actual_owners_and_preserves_complete_order() {
    let tex = |id, bytes, format| T {
        allocation_id: id,
        logical_bytes: bytes,
        format,
    };
    let config = crate::production::ProductionRendererConfig::default();
    let graph = CompiledProductionGraph::compile(config).unwrap();
    let old = graph.passes().to_vec();
    let sources = GlassGraphSources {
        extent: [5, 3],
        samples: 1,
        hdr: tex(10, 120, F::Rgba16Float),
        depth: tex(11, 60, F::Depth32Float),
    };
    let view = GlassGraphView {
        output_slot: 0,
        rect: crate::canvas::PhysicalCanvasRect {
            x: 0,
            y: 0,
            width: 5,
            height: 3,
        },
        extent: [5, 3],
        mip_count: 3,
        color: tex(12, 144, F::Rgba16Float),
        depth: tex(13, 60, F::R32Float),
    };
    let uniform = GlassGraphBuffer {
        allocation_id: 14,
        logical_bytes: 256,
        stride: 256,
    };
    let draw = GlassGraphBuffer {
        allocation_id: 1,
        logical_bytes: 256,
        stride: 256,
    };
    let sampling = GlassGraphBuffer {
        allocation_id: 2,
        logical_bytes: 128,
        stride: 128,
    };
    let layout = std::sync::Arc::new(
        GlassGraphLayout::new(vec![view], uniform, draw, vec![sampling]).unwrap(),
    );
    assert!(
        graph
            .clone()
            .with_glass_resources(config, layout.clone(), None)
            .is_err()
    );
    let with = graph
        .clone()
        .with_glass_resources(config, layout, Some(sources))
        .unwrap();
    let pos = |p| with.passes().iter().position(|k| *k == p).unwrap();
    assert!(pos(P::HdrForward) < pos(P::OpaqueSnapshot));
    assert!(pos(P::OpaqueSnapshot) < pos(P::OpaquePyramid));
    assert!(pos(P::OpaquePyramid) < pos(P::GlassForward));
    assert!(pos(P::GlassForward) < pos(P::HdrCoverageTransparent));
    assert!(pos(P::HdrCoverageTransparent) < pos(P::Tonemap));
    // 同一次 GLB 覆写透射导出：真 HDR 仍是主图资源，不能成为玻璃专用别名。
    let capture = |allocation_id| {
        use crate::production::{
            OutputCaptureGraphCopy, OutputCaptureGraphLayout, OutputCaptureGraphRole,
        };
        OutputCaptureGraphLayout::new(
            50,
            768,
            vec![OutputCaptureGraphCopy {
                role: OutputCaptureGraphRole::LinearHdr,
                source_allocation_id: allocation_id,
                source_bytes: 120,
                source_extent: [5, 3],
                rect: [0, 0, 5, 3],
                mip_level: 0,
                array_layer: 0,
                buffer_offset: 0,
                bytes_per_row: 256,
                bytes_per_texel: 8,
            }],
        )
        .unwrap()
    };
    let captured = with
        .with_output_capture_resources(config, capture(10))
        .unwrap();
    let hdr = captured
        .graph()
        .resources()
        .find(|r| r.name == "hdr_scene_allocation_10")
        .unwrap();
    let reader = captured.graph().passes().find(|p| {
        p.inputs.iter().any(|i| i.0 == hdr.id)
            && p.outputs.iter().any(|o| {
                captured
                    .graph()
                    .get_resource(o.0)
                    .is_some_and(|r| r.name == "output_readback_target_50")
            })
    });
    assert!(reader.is_some());
    assert!(
        with.with_output_capture_resources(config, capture(49))
            .is_err()
    );
    assert_eq!(
        graph
            .with_glass_resources(config, Default::default(), None)
            .unwrap()
            .passes(),
        old
    );
    let mut bad = view;
    bad.color.logical_bytes -= 1;
    assert!(GlassGraphLayout::new(vec![bad], uniform, draw, vec![sampling]).is_err());
}
