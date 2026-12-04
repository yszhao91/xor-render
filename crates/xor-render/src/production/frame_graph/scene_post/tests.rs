//! 检查原真实Graph插点及资源，零Post不新增任何pass。
use super::*;
use crate::canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect};
use crate::production::frame_graph::*;
use crate::production::ProductionRendererConfig;
use crate::AccessMode;
use std::sync::Arc;
fn auxiliary() -> Arc<AuxiliaryGraphLayout> {
    let texture = |id, format: AuxiliaryGraphFormat| AuxiliaryGraphTexture {
        allocation_id: id,
        format,
        logical_bytes: 32 * 16 * format.bytes_per_pixel(),
    };
    Arc::new(
        AuxiliaryGraphLayout::new(
            vec![AuxiliaryGraphView {
                output_slot: 0,
                view_id: "scene".into(),
                extent: [32, 16],
                rect: PhysicalCanvasRect::new(0, 0, 32, 16),
                requested: CanvasAuxiliaryOutputs {
                    depth: true,
                    ..Default::default()
                },
                source_sample_count: 1,
                source_predicted_previous_depth: None,
                predicted_previous_depth: None,
                source_depth: texture(11, AuxiliaryGraphFormat::Depth32Float),
                source_normal_roughness: None,
                source_object_id: None,
                depth: Some(texture(12, AuxiliaryGraphFormat::R32Float)),
                normal_roughness: None,
                object_id: None,
                source_motion_vectors: None,
                motion_vectors: None,
            }],
            None,
        )
        .unwrap(),
    )
}
#[test]
fn actual_scene_post_reads_resolved_depth_and_becomes_bloom_tone_source() {
    let config = ProductionRendererConfig::default();
    let base = CompiledProductionGraph::compile(config)
        .unwrap()
        .with_auxiliary_outputs(config, auxiliary())
        .unwrap();
    assert!(!base.passes().contains(&ProductionPass::AuthorScenePost));
    let layout = Arc::new(
        ScenePostGraphLayout::new(
            1,
            TemporalColorGraphTexture {
                allocation_id: 900,
                logical_bytes: 4096,
                extent: [32, 16],
                format: TemporalColorGraphFormat::Rgba16Float,
            },
            None,
        )
        .unwrap(),
    );
    let post = base.with_scene_post_resources(config, layout).unwrap();
    let (graph, mapped) = post.rebuild_before_occlusion_query(config).unwrap();
    let pass = |kind| {
        graph
            .get_pass(mapped.iter().find(|(_, p)| *p == kind).unwrap().0)
            .unwrap()
    };
    let author = pass(ProductionPass::AuthorScenePost);
    let resource = graph
        .resources()
        .find(|r| r.name == "scene_post_hdr_900")
        .unwrap();
    assert_eq!(resource.size, Some(4096));
    assert_eq!(author.outputs, vec![(resource.id, AccessMode::Write)]);
    let depth_resource = |role, allocation_id, format| {
        let access = post
            .auxiliary_outputs_accesses()
            .iter()
            .find(|access| access.role == role)
            .unwrap();
        assert_eq!(access.texture.allocation_id, allocation_id);
        assert_eq!(access.texture.format, format);
        let name = super::super::auxiliary::access::resource_name(access);
        let texture = graph.resources().find(|r| r.name == name).unwrap();
        assert_eq!(texture.size, Some(access.texture.logical_bytes));
        texture.id
    };
    let raw = depth_resource(
        AuxiliaryGraphRole::SourceDepth,
        11,
        AuxiliaryGraphFormat::Depth32Float,
    );
    let resolved = depth_resource(
        AuxiliaryGraphRole::Depth,
        12,
        AuxiliaryGraphFormat::R32Float,
    );
    let resolve = pass(ProductionPass::ScreenSurfaceResolve);
    assert!(resolve.inputs.contains(&(raw, AccessMode::Read)));
    assert_eq!(resolve.outputs, vec![(resolved, AccessMode::Write)]);
    assert_eq!(author.inputs.len(), 2);
    assert!(author.inputs.contains(&(resolved, AccessMode::Read)));
    assert!(!author.inputs.contains(&(raw, AccessMode::Read)));
    for kind in [ProductionPass::BloomExtract, ProductionPass::Tonemap] {
        assert!(pass(kind).inputs.contains(&(resource.id, AccessMode::Read)));
        assert!(
            post.passes()
                .iter()
                .position(|p| *p == ProductionPass::AuthorScenePost)
                .unwrap()
                < post.passes().iter().position(|p| *p == kind).unwrap()
        );
    }
    let disabled = post
        .with_scene_post_resources(config, Arc::default())
        .unwrap();
    assert!(!disabled.passes().contains(&ProductionPass::AuthorScenePost));
}
#[test]
fn enabled_post_without_real_depth_and_wrong_capacity_are_rejected() {
    let output = TemporalColorGraphTexture {
        allocation_id: 900,
        logical_bytes: 4096,
        extent: [32, 16],
        format: TemporalColorGraphFormat::Rgba16Float,
    };
    assert!(ScenePostGraphLayout::new(0, output, None).is_err());
    assert!(ScenePostGraphLayout::new(
        1,
        TemporalColorGraphTexture {
            logical_bytes: 4095,
            ..output
        },
        None
    )
    .is_err());
    let config = ProductionRendererConfig::default();
    let layout = Arc::new(ScenePostGraphLayout::new(1, output, None).unwrap());
    assert!(CompiledProductionGraph::compile(config)
        .unwrap()
        .with_scene_post_resources(config, layout)
        .is_err());
}
