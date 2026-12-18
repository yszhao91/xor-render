//! 只验证真正图目录的身份/顺序；不是TAA图像或性能证明。
use super::*;
use crate::production::frame_graph::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, PhysicalCanvasRect},
    AccessMode,
};
use std::sync::Arc;

fn color_layout() -> Arc<TemporalColorGraphLayout> {
    let textures = |first| {
        [
            TemporalColorGraphFormat::Rgba16Float,
            TemporalColorGraphFormat::R32Float,
            TemporalColorGraphFormat::R32Uint,
            TemporalColorGraphFormat::R8Unorm,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, format)| TemporalColorGraphTexture {
            allocation_id: first + i as u64,
            logical_bytes: 32 * 32 * format.bytes_per_pixel(),
            extent: [32; 2],
            format,
        })
        .collect::<Vec<_>>()
    };
    Arc::new(
        TemporalColorGraphLayout::new(
            1,
            textures(200).try_into().unwrap(),
            textures(204).try_into().unwrap(),
            TemporalGraphBuffer {
                allocation_id: 208,
                logical_bytes: 4096,
                usage: TemporalGraphBufferUsage::UniformCopyDestination,
            },
        )
        .unwrap(),
    )
}
fn auxiliary(samples: u32) -> Arc<AuxiliaryGraphLayout> {
    let texture = |allocation_id, format: AuxiliaryGraphFormat, s| AuxiliaryGraphTexture {
        allocation_id,
        logical_bytes: 32 * 32 * format.bytes_per_pixel() * u64::from(s),
        format,
    };
    Arc::new(
        AuxiliaryGraphLayout::new(
            vec![AuxiliaryGraphView {
                output_slot: 0,
                view_id: "taa".into(),
                extent: [32; 2],
                rect: PhysicalCanvasRect::new(0, 0, 32, 32),
                requested: CanvasAuxiliaryOutputs {
                    depth: true,
                    object_id: true,
                    motion_vectors: true,
                    ..Default::default()
                },
                source_sample_count: samples,
                source_depth: texture(100, AuxiliaryGraphFormat::Depth32Float, samples),
                source_normal_roughness: None,
                source_object_id: Some(texture(101, AuxiliaryGraphFormat::Rg16Uint, samples)),
                source_motion_vectors: Some(texture(
                    102,
                    AuxiliaryGraphFormat::Rgba16Float,
                    samples,
                )),
                source_predicted_previous_depth: Some(texture(
                    103,
                    AuxiliaryGraphFormat::R32Float,
                    samples,
                )),
                depth: Some(texture(104, AuxiliaryGraphFormat::R32Float, 1)),
                normal_roughness: None,
                object_id: Some(texture(105, AuxiliaryGraphFormat::R32Uint, 1)),
                motion_vectors: Some(texture(106, AuxiliaryGraphFormat::Rgba16Float, 1)),
                predicted_previous_depth: Some(texture(107, AuxiliaryGraphFormat::R32Float, 1)),
            }],
            Some(AuxiliaryGraphBuffer {
                allocation_id: 108,
                logical_bytes: 4,
                usage: AuxiliaryGraphBufferUsage::Storage,
            }),
        )
        .unwrap(),
    )
}
fn sources(samples: u32) -> TemporalColorGraphSources {
    let texture = |allocation_id, format: AuxiliaryGraphFormat, s| AuxiliaryGraphTexture {
        allocation_id,
        logical_bytes: 32 * 32 * format.bytes_per_pixel() * u64::from(s),
        format,
    };
    TemporalColorGraphSources {
        extent: [32; 2],
        sample_count: samples,
        hdr: texture(300, AuxiliaryGraphFormat::Rgba16Float, 1),
        main_depth: texture(301, AuxiliaryGraphFormat::Depth32Float, samples),
        reactive_source: (samples > 1)
            .then(|| texture(302, AuxiliaryGraphFormat::R8Unorm, samples)),
        reactive: texture(303, AuxiliaryGraphFormat::R8Unorm, 1),
    }
}
fn motion() -> Arc<TemporalGraphLayout> {
    use TemporalGraphBufferUsage as U;
    let buffers = [
        (1, 144, U::StorageCopySourceDestination),
        (2, 144, U::StorageCopyDestination),
        (110, 4096, U::UniformCopyDestination),
    ]
    .map(
        |(allocation_id, logical_bytes, usage)| TemporalGraphBuffer {
            allocation_id,
            logical_bytes,
            usage,
        },
    );
    Arc::new(
        TemporalGraphLayout::new(
            true,
            1,
            buffers,
            Some(TemporalGraphBuffer {
                allocation_id: 111,
                logical_bytes: 16,
                usage: U::UniformCopyDestination,
            }),
        )
        .unwrap(),
    )
}

#[test]
fn temporal_color_actual_resources_preserve_motion_capture_and_unique_post_source() {
    for mode in [
        crate::production::SceneMsaaMode::Disabled,
        crate::production::SceneMsaaMode::Msaa4x,
    ] {
        let samples = mode.sample_count();
        let config = crate::production::ProductionRendererConfig {
            scene_msaa: mode,
            temporal_aa: crate::production::TemporalAaMode::Taa,
            gpu_mesh_lod: true,
            ..Default::default()
        };
        let aux = auxiliary(samples);
        let color = color_layout();
        let motion = motion();
        let sources = sources(samples);
        super::validation::validate_frame(&color, Some(sources), &aux, &motion, samples).unwrap();
        let (graph, mapped) =
            crate::production::frame_graph::assembly::scene::build_with_temporal_color_resources(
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
                &aux,
                &motion,
                &color,
                Some(sources),
            );
        super::access::validate_postconditions(&graph, &mapped, &color, Some(sources)).unwrap();
        crate::production::frame_graph::temporal::access::validate_postconditions(
            &graph, &mapped, &motion,
        )
        .unwrap();
        crate::production::frame_graph::auxiliary::validate_postconditions(&graph, &mapped, &aux)
            .unwrap();
        let pass = |kind| {
            graph
                .get_pass(mapped.iter().find(|(_, p)| *p == kind).unwrap().0)
                .unwrap()
        };
        assert_eq!(pass(ProductionPass::TemporalCapture).outputs.len(), 4);
        let role = |name: &str| graph.resources().find(|r| r.name == name).unwrap().id;
        assert!(pass(ProductionPass::TemporalAa)
            .inputs
            .contains(&(role("temporal_color_input_reactive_203"), AccessMode::Read)));
        assert!(pass(ProductionPass::TemporalCapture)
            .inputs
            .contains(&(role("temporal_color_reactive_303"), AccessMode::Read)));
        assert!(pass(ProductionPass::TemporalCapture).outputs.contains(&(
            role("temporal_color_candidate_reactive_207"),
            AccessMode::Write
        )));
        assert_eq!(
            color.inputs().iter().map(|t| t.logical_bytes).sum::<u64>(),
            17 * 32 * 32
        );
        assert_eq!(
            color
                .candidates()
                .iter()
                .map(|t| t.logical_bytes)
                .sum::<u64>(),
            17 * 32 * 32
        );
        let selected = graph
            .resources()
            .find(|r| r.name == "mesh_lod_selected_levels")
            .unwrap()
            .id;
        assert!(pass(ProductionPass::TemporalCapture)
            .inputs
            .contains(&(selected, AccessMode::Read)));
        assert!(pass(ProductionPass::ScreenSurface)
            .inputs
            .contains(&(selected, AccessMode::Read)));
        assert_eq!(
            graph.topological_sort().unwrap().last(),
            Some(&pass(ProductionPass::TemporalCapture).id)
        );
        let compiled = CompiledProductionGraph::compile_with_geometry(
            config,
            EnvironmentGraphState::Legacy,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Render,
            Arc::from([]),
        );
        // 实际公共联合入口也必须保留相同目录；名称不依赖shader CPU镜像。
        let compiled = compiled
            .unwrap()
            .with_auxiliary_outputs(config, aux)
            .unwrap()
            .with_temporal_resources(config, motion)
            .unwrap()
            .with_temporal_color_resources(config, color, Some(sources))
            .unwrap();
        assert!(compiled.passes().contains(&ProductionPass::TemporalAa));
        assert_eq!(
            compiled
                .passes()
                .contains(&ProductionPass::TemporalReactiveResolve),
            samples > 1
        );
        let gap = compiled
            .with_auxiliary_outputs(config, Arc::default())
            .unwrap()
            .with_temporal_resources(config, Arc::default())
            .unwrap()
            .with_temporal_color_resources(config, Arc::default(), None)
            .unwrap();
        assert!(!gap.temporal_color_layout().enabled());
        assert!(!gap.passes().contains(&ProductionPass::TemporalAa));
    }
}

#[test]
fn temporal_color_rejects_aliases_incomplete_internal_inputs_and_old_depth_substitution() {
    let layout = color_layout();
    let aux = auxiliary(1);
    let motion = motion();
    let input = std::array::from_fn(|i| layout.inputs()[i]);
    let mut candidate = std::array::from_fn(|i| layout.candidates()[i]);
    candidate[3].logical_bytes *= 4;
    assert!(TemporalColorGraphLayout::new(1, input, candidate, layout.uniform().unwrap()).is_err());
    candidate[3] = input[3];
    assert!(TemporalColorGraphLayout::new(1, input, candidate, layout.uniform().unwrap()).is_err());
    let mut s = sources(1);
    s.hdr.allocation_id = layout.inputs()[0].allocation_id;
    assert!(super::validation::validate_frame(&layout, Some(s), &aux, &motion, 1).is_err());
    s = sources(1);
    s.reactive_source = Some(s.reactive);
    assert!(super::validation::validate_frame(&layout, Some(s), &aux, &motion, 1).is_err());
    let mut views = aux.views().to_vec();
    views[0].predicted_previous_depth = views[0].depth;
    assert!(AuxiliaryGraphLayout::new(views, aux.source_ids()).is_err());
    assert!(super::validation::validate_frame(&layout, None, &aux, &motion, 1).is_err());
}

#[test]
fn temporal_depth_reuse_requires_explicit_matching_surface_source() {
    for samples in [1, 4] {
        let mut aux = (*auxiliary(samples)).clone();
        let mut s = sources(samples);
        s.main_depth = aux.views()[0].source_depth;
        let color = color_layout();
        let motion = motion();
        let validate = |s, aux: &AuxiliaryGraphLayout| {
            super::validation::validate_frame(&color, Some(s), aux, &motion, samples)
        };
        assert!(validate(s, &aux).is_err());
        aux.shared_main_depth = true;
        validate(s, &aux).unwrap();
        s.main_depth.allocation_id = aux.views()[0].depth.unwrap().allocation_id;
        assert!(validate(s, &aux).is_err());
    }
}
