//! 校验真实目录、共享atlas、无需求零图与主图选择的实际资源拓扑。
use super::*;
use crate::production::frame_graph::*;
use crate::{
    production::{ProductionRendererConfig, SceneMsaaMode},
    AccessMode,
};
use std::sync::Arc;

pub(super) fn texture(
    id: u64,
    format: AuxiliaryGraphFormat,
    samples: u32,
) -> AuxiliaryGraphTexture {
    AuxiliaryGraphTexture {
        allocation_id: id,
        format,
        logical_bytes: 64 * 32 * format.bytes_per_pixel() * u64::from(samples),
    }
}
pub(super) fn view(
    slot: u32,
    samples: u32,
    requested: CanvasAuxiliaryOutputs,
) -> AuxiliaryGraphView {
    use AuxiliaryGraphFormat as F;
    AuxiliaryGraphView {
        output_slot: slot,
        view_id: format!("view{slot}"),
        extent: [64, 32],
        rect: PhysicalCanvasRect::new(slot * 32, 0, 32, 32),
        requested,
        source_sample_count: samples,
        source_predicted_previous_depth: None,
        predicted_previous_depth: None,
        source_depth: texture(100, F::Depth32Float, samples),
        source_normal_roughness: requested
            .normal_roughness
            .then(|| texture(101, F::Rgba16Float, samples)),
        source_object_id: requested
            .object_id
            .then(|| texture(102, F::Rg16Uint, samples)),
        depth: requested.depth.then(|| texture(103, F::R32Float, 1)),
        normal_roughness: requested
            .normal_roughness
            .then(|| texture(104, F::Rgba16Float, 1)),
        object_id: requested.object_id.then(|| texture(105, F::R32Uint, 1)),
        source_motion_vectors: requested
            .motion_vectors
            .then(|| texture(107, F::Rgba16Float, samples)),
        motion_vectors: requested
            .motion_vectors
            .then(|| texture(108, F::Rgba16Float, 1)),
    }
}
pub(super) fn ids() -> AuxiliaryGraphBuffer {
    AuxiliaryGraphBuffer {
        allocation_id: 106,
        logical_bytes: 16,
        usage: AuxiliaryGraphBufferUsage::Storage,
    }
}

#[test]
fn shared_atlas_has_one_actual_allocation_per_role_and_explicit_resolve_at_one_and_four_samples() {
    let all = CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        object_id: true,
        motion_vectors: false,
    };
    for samples in [1, 4] {
        let layout = AuxiliaryGraphLayout::new(
            vec![view(0, samples, all), view(1, samples, all)],
            Some(ids()),
        )
        .unwrap();
        assert_eq!(layout.accesses().len(), 6);
        assert_eq!(
            layout.resolve_policy(),
            AuxiliaryResolvePolicy::NearestReverseDepthLowestSample
        );
        assert_eq!(
            layout.depth_convention(),
            AuxiliaryDepthConvention::ReverseZeroToOne
        );
        for a in layout.accesses() {
            assert!(a.store);
            assert_eq!(
                a.clear,
                if matches!(
                    a.role,
                    AuxiliaryGraphRole::Depth | AuxiliaryGraphRole::SourceDepth
                ) {
                    AuxiliaryGraphClear::DepthZero
                } else {
                    AuxiliaryGraphClear::Zero
                }
            );
            if a.writer == ProductionPass::ScreenSurface {
                assert_eq!(a.sample_count, samples);
                assert_eq!(a.sampled_by, Some(ProductionPass::ScreenSurfaceResolve));
            } else {
                assert_eq!(a.sample_count, 1);
                assert_eq!(a.sampled_by, None);
            }
        }
    }
}

#[test]
fn unrequested_exports_are_absent_but_internal_source_depth_remains_necessary() {
    let normal = CanvasAuxiliaryOutputs {
        normal_roughness: true,
        ..Default::default()
    };
    let layout = AuxiliaryGraphLayout::new(vec![view(0, 1, normal)], None).unwrap();
    assert_eq!(layout.accesses().len(), 3);
    assert!(layout.views()[0].depth.is_none());
    assert!(layout.source_ids().is_none());
    let config = ProductionRendererConfig::default();
    let original = CompiledProductionGraph::compile(config).unwrap();
    let disabled = original
        .clone()
        .with_auxiliary_outputs(config, Arc::default())
        .unwrap();
    assert_eq!(original, disabled);
}

#[test]
fn invalid_descriptors_and_view_qualifications_are_rejected_before_compilation() {
    let all = CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        object_id: true,
        motion_vectors: false,
    };
    for case in 0..13 {
        let mut a = view(0, 4, all);
        let mut b = view(1, 4, all);
        match case {
            0 => a.source_depth.logical_bytes -= 4,
            1 => a.source_depth.allocation_id = 0,
            2 => a.normal_roughness = a.source_normal_roughness,
            3 => a.depth = None,
            4 => a.source_object_id.as_mut().unwrap().format = AuxiliaryGraphFormat::R32Uint,
            5 => a.rect.width = 65,
            6 => b.rect.x = 31,
            7 => b.view_id = a.view_id.clone(),
            8 => b.output_slot = a.output_slot,
            9 => a.requested.depth = false,
            10 => b.source_sample_count = 2,
            11 => a.extent = [u32::MAX; 2],
            12 => b.source_depth.allocation_id = 200,
            _ => unreachable!(),
        }
        assert!(
            AuxiliaryGraphLayout::new(vec![a, b], Some(ids())).is_err(),
            "case {case}"
        );
    }
    assert!(AuxiliaryGraphLayout::new(vec![view(0, 1, all)], None).is_err());
    assert!(AuxiliaryGraphLayout::new(Vec::new(), Some(ids())).is_err());
}

#[test]
fn actual_lod_selection_and_source_arguments_are_shared_with_surface_before_resolve() {
    let config = ProductionRendererConfig {
        gpu_mesh_lod: true,
        scene_msaa: SceneMsaaMode::Msaa4x,
        ..Default::default()
    };
    let depth = CanvasAuxiliaryOutputs {
        depth: true,
        ..Default::default()
    };
    let layout = AuxiliaryGraphLayout::new(vec![view(0, 4, depth)], None).unwrap();
    let (graph, mapped) = super::super::assembly::scene::build_with_auxiliary_resources(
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
        &Default::default(),
        &layout,
    );
    super::access::validate_postconditions(&graph, &mapped, &layout).unwrap();
    let pass = |kind| {
        graph
            .get_pass(mapped.iter().find(|(_, p)| *p == kind).unwrap().0)
            .unwrap()
    };
    let lod = pass(ProductionPass::GpuMeshLod);
    let hdr = pass(ProductionPass::HdrForward);
    let surface = pass(ProductionPass::ScreenSurface);
    for name in ["visible_instance_ids", "indexed_indirect_arguments"] {
        let id = graph.resources().find(|r| r.name == name).unwrap().id;
        assert!(lod.outputs.contains(&(id, AccessMode::Write)));
        assert!(hdr.inputs.contains(&(id, AccessMode::Read)));
        assert!(surface.inputs.contains(&(id, AccessMode::Read)));
    }
    let bases = graph
        .resources()
        .find(|r| r.name == "mesh_lod_visible_draw_bases")
        .unwrap()
        .id;
    assert!(hdr.inputs.contains(&(bases, AccessMode::Read)));
    assert!(surface.inputs.contains(&(bases, AccessMode::Read)));
    let compiled = CompiledProductionGraph::compile_with_environment_and_occlusion_and_lod(
        config,
        EnvironmentGraphState::Legacy,
        OcclusionGraphState::Disabled,
        MeshLodGraphState::Render,
    )
    .unwrap()
    .with_auxiliary_outputs(config, Arc::new(layout))
    .unwrap();
    let index = |kind| compiled.passes().iter().position(|p| *p == kind).unwrap();
    assert!(index(ProductionPass::GpuMeshLod) < index(ProductionPass::ScreenSurface));
    assert!(index(ProductionPass::ScreenSurface) < index(ProductionPass::ScreenSurfaceResolve));
}

#[test]
fn temporal_direct_access_requires_a_complete_single_sample_pair() {
    use AuxiliaryGraphFormat as F;
    let mut v = view(
        0,
        1,
        CanvasAuxiliaryOutputs {
            depth: true,
            normal_roughness: true,
            object_id: true,
            motion_vectors: true,
        },
    );
    v.source_predicted_previous_depth = Some(texture(109, F::R32Float, 1));
    v.predicted_previous_depth = v.source_predicted_previous_depth;
    assert!(AuxiliaryGraphLayout::new(vec![v.clone()], Some(ids())).is_err());
    v.motion_vectors = v.source_motion_vectors;
    let layout = AuxiliaryGraphLayout::new(vec![v.clone()], Some(ids())).unwrap();
    assert_eq!(layout.accesses().len(), 8);
    for role in [
        AuxiliaryGraphRole::MotionVectors,
        AuxiliaryGraphRole::PredictedPreviousDepth,
    ] {
        let a = layout.accesses().iter().find(|a| a.role == role).unwrap();
        assert_eq!(a.writer, ProductionPass::ScreenSurface);
        assert!(a.sampled_by.is_none());
    }
    v.source_object_id = v.object_id;
    let compact = AuxiliaryGraphLayout::new(vec![v.clone()], Some(ids())).unwrap();
    assert_eq!(compact.accesses().len(), 7);
    let id = compact
        .accesses()
        .iter()
        .find(|a| a.role == AuxiliaryGraphRole::ObjectId)
        .unwrap();
    assert_eq!(id.writer, ProductionPass::ScreenSurface);
    assert_eq!(id.sampled_by, Some(ProductionPass::ScreenSurfaceResolve));
    v.source_sample_count = 4;
    assert!(AuxiliaryGraphLayout::new(vec![v], Some(ids())).is_err());
}
