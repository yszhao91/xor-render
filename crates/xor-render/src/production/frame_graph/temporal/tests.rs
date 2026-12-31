//! 合并检验真实票据、跨账本数值身份与最后捕获；不模拟GPU图像正确性。
use super::*;
use crate::production::frame_graph::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect},
    AccessMode,
};
use std::sync::Arc;

fn owned() -> [TemporalGraphBuffer; 3] {
    use TemporalGraphBufferUsage as U;
    [
        (1, 144, U::StorageCopySourceDestination),
        (2, 144, U::StorageCopyDestination),
        (1, 4096, U::UniformCopyDestination),
    ]
    .map(
        |(allocation_id, logical_bytes, usage)| TemporalGraphBuffer {
            allocation_id,
            logical_bytes,
            usage,
        },
    )
}
fn params() -> TemporalGraphBuffer {
    TemporalGraphBuffer {
        allocation_id: 2,
        logical_bytes: 16,
        usage: TemporalGraphBufferUsage::UniformCopyDestination,
    }
}

#[test]
fn temporal_owned_fees_and_usage_are_bounded_without_cross_ledger_identity_aliases() {
    // 两个账本可拥有相同数字id，candidate/input与uniform/params分别禁止同域别名。
    for storage in [true, false] {
        let layout = TemporalGraphLayout::new(storage, 1, owned(), storage.then(params)).unwrap();
        assert_eq!(layout.buffers(), &owned());
        assert_eq!(layout.capture_params(), storage.then(params));
    }
    for case in 0..8 {
        let mut owned = owned();
        let mut capture = Some(params());
        let mut mask = 1;
        match case {
            0 => owned[0].allocation_id = 0,
            1 => owned[1].allocation_id = owned[0].allocation_id,
            2 => owned[0].logical_bytes = 143,
            3 => owned[1].logical_bytes = 288,
            4 => owned[2].logical_bytes = 128,
            5 => capture.as_mut().unwrap().allocation_id = owned[2].allocation_id,
            6 => capture = None,
            7 => mask = 1 << 16,
            _ => unreachable!(),
        }
        assert!(
            TemporalGraphLayout::new(true, mask, owned, capture).is_err(),
            "case {case}"
        );
    }
    assert!(!TemporalGraphLayout::default().enabled());
}

#[test]
fn temporal_capture_preserves_actual_lod_count_and_surface_readers_and_gap_removes_pass() {
    use DrawCountGraphUsage as U;
    let config = crate::production::ProductionRendererConfig {
        gpu_multi_draw: true,
        gpu_mesh_lod: true,
        ..Default::default()
    };
    let count = DrawCountGraphLayout {
        source: Some(DrawCountGraphSource::MeshLod),
        source_args: Some(DrawCountGraphBuffer {
            allocation_id: 1,
            logical_bytes: 2560,
            usage: U::StorageIndirect,
        }),
        buffers: [32, 16, 16, 1280, 64, 4096, 256]
            .into_iter()
            .zip([
                U::Storage,
                U::Storage,
                U::Storage,
                U::StorageIndirect,
                U::StorageIndirect,
                U::Uniform,
                U::Uniform,
            ])
            .enumerate()
            .map(|(i, (logical_bytes, usage))| DrawCountGraphBuffer {
                allocation_id: i as u64 + 2,
                logical_bytes,
                usage,
            })
            .collect(),
        active_view_mask: 1,
        entries: 4,
        runs: 1,
        source_bins: 4,
        source_depth_bytes: 0,
        maximum_commands: 4,
        params_stride: 256,
        stage_stride: 256,
    };
    let texture = |allocation_id, format: AuxiliaryGraphFormat| AuxiliaryGraphTexture {
        allocation_id,
        logical_bytes: 32 * 32 * format.bytes_per_pixel(),
        format,
    };
    let auxiliary = Arc::new(
        AuxiliaryGraphLayout::new(
            vec![AuxiliaryGraphView {
                output_slot: 0,
                view_id: "motion".into(),
                extent: [32; 2],
                rect: PhysicalCanvasRect::new(0, 0, 32, 32),
                requested: CanvasAuxiliaryOutputs {
                    motion_vectors: true,
                    ..Default::default()
                },
                source_sample_count: 1,
                source_predicted_previous_depth: None,
                predicted_previous_depth: None,
                source_depth: texture(100, AuxiliaryGraphFormat::Depth32Float),
                source_normal_roughness: None,
                source_object_id: None,
                source_motion_vectors: Some(texture(101, AuxiliaryGraphFormat::Rgba16Float)),
                depth: None,
                normal_roughness: None,
                object_id: None,
                motion_vectors: Some(texture(102, AuxiliaryGraphFormat::Rgba16Float)),
            }],
            None,
        )
        .unwrap(),
    );
    let temporal = Arc::new(TemporalGraphLayout::new(true, 1, owned(), Some(params())).unwrap());
    let (graph, mapped) = super::super::assembly::scene::build_with_scene_post_resources(
        config,
        EnvironmentGraphState::Legacy,
        None,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Render,
        &[],
        &[],
        &Default::default(),
        &Default::default(),
        &Default::default(),
        &count,
        &auxiliary,
        &temporal,
        &Default::default(),
        None,
        &Default::default(),
        &Default::default(),
    );
    super::access::validate_views(&temporal, &auxiliary).unwrap();
    super::access::validate_postconditions(&graph, &mapped, &temporal).unwrap();
    super::super::auxiliary::validate_postconditions(&graph, &mapped, &auxiliary).unwrap();
    let pass = |kind| {
        graph
            .get_pass(mapped.iter().find(|(_, p)| *p == kind).unwrap().0)
            .unwrap()
    };
    let selected = graph
        .resources()
        .find(|r| r.name == "mesh_lod_selected_levels")
        .unwrap();
    assert!(pass(ProductionPass::GpuMeshLod)
        .outputs
        .contains(&(selected.id, AccessMode::Write)));
    assert!(pass(ProductionPass::TemporalCapture)
        .inputs
        .contains(&(selected.id, AccessMode::Read)));
    assert!(pass(ProductionPass::ScreenSurface)
        .inputs
        .contains(&(selected.id, AccessMode::Read)));
    let packed = graph
        .resources()
        .find(|r| r.name == "draw_count_MeshLod_packed_5")
        .unwrap();
    assert!(pass(ProductionPass::ScreenSurface)
        .inputs
        .contains(&(packed.id, AccessMode::Read)));
    let sorted = graph.topological_sort().unwrap();
    assert_eq!(
        sorted.last(),
        Some(&pass(ProductionPass::TemporalCapture).id)
    );
    let compiled = CompiledProductionGraph::compile_with_draw_count_resources(
        config,
        EnvironmentGraphState::Legacy,
        None,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Render,
        Arc::from([]),
        Arc::from([]),
        Arc::default(),
        Arc::default(),
        Arc::default(),
        Arc::new(count),
    )
    .unwrap()
    .with_auxiliary_outputs(config, auxiliary)
    .unwrap()
    .with_temporal_resources(config, temporal)
    .unwrap();
    assert_eq!(
        compiled.passes().last(),
        Some(&ProductionPass::TemporalCapture)
    );
    let gap = compiled
        .with_auxiliary_outputs(config, Arc::default())
        .unwrap()
        .with_temporal_resources(config, Arc::default())
        .unwrap();
    assert!(!gap.temporal_layout().enabled());
    assert!(!gap.passes().contains(&ProductionPass::TemporalCapture));
    assert!(gap.passes().contains(&ProductionPass::GpuMeshLod));
    assert!(gap.passes().contains(&ProductionPass::GpuDrawCount));
}
