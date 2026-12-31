//! 检查原真实Graph插点及资源，零Post不新增任何pass。
mod batch;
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
fn with_post(config: ProductionRendererConfig) -> CompiledProductionGraph {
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
    base.with_scene_post_resources(config, layout).unwrap()
}

#[test]
fn streaming_replay_preserves_particles_and_author_post() {
    use ProductionPass::*;
    let config = ProductionRendererConfig::default();
    let emitter = ParticleGraphEmitter {
        capacity: 1,
        view_stride: 320,
        buffers: std::array::from_fn(|i| ParticleGraphBuffer {
            allocation_id: 100 + i as u64,
            logical_bytes: [64, 64, 4, 16, 96, 5120][i],
        }),
    };
    let particles = Arc::new(ParticleGraphLayout::new(vec![emitter]).unwrap());
    let base = with_post(config)
        .with_particle_resources(config, particles.clone())
        .unwrap();
    let writes = Arc::new(
        TextureStreamingGraphLayout::new(vec![TextureStreamingGraphTexture {
            allocation_id: 701,
            extent: [4, 4],
            logical_bytes: 64,
            mip_count: 1,
            format: MaterialGraphTextureFormat::Rgba8Unorm,
        }])
        .unwrap(),
    );
    // 上传+天气、风场、时间历史更换、取消候选均不能抹去其它已准入域。
    let streamed = base
        .clone()
        .with_texture_streaming_resources(config, writes.clone())
        .unwrap();
    let wind = WindGraphBuffer {
        allocation_id: 77,
        logical_bytes: 64,
        stride: 64,
        recipes: 1,
    };
    let weather = streamed
        .clone()
        .with_weather_buffers(config, Some(78), None)
        .unwrap()
        .with_wind_resources(config, Some(wind))
        .unwrap()
        .with_temporal_resources(config, Arc::default())
        .unwrap()
        .with_glass_resources(config, Arc::default(), None)
        .unwrap();
    assert_eq!(weather.passes(), streamed.passes());
    let (graph, mapped) = weather.rebuild_resources(config).unwrap();
    let upload = mapped
        .iter()
        .find(|(_, kind)| *kind == SceneUpload)
        .unwrap()
        .0;
    let candidate = graph
        .resources()
        .find(|r| {
            r.name
                .starts_with("texture_streaming_candidate_allocation_701_")
        })
        .unwrap();
    assert_eq!(
        graph.get_pass(upload).unwrap().outputs,
        [(candidate.id, AccessMode::Write)]
    );
    assert!(graph
        .passes()
        .all(|p| !p.inputs.iter().any(|(id, _)| *id == candidate.id)));
    assert!(weather
        .clone()
        .with_auxiliary_outputs(config, Arc::default())
        .is_err());
    assert!(weather
        .clone()
        .with_weather_buffers(
            ProductionRendererConfig {
                scene_msaa: crate::production::SceneMsaaMode::Msaa4x,
                ..config
            },
            None,
            None
        )
        .is_err());
    drop(weather);
    assert!(base.texture_streaming_layout().writes().is_empty());
    let mut current = base.clone();
    for layout in [writes.clone(), writes, Arc::default()] {
        current = current
            .with_texture_streaming_resources(config, layout.clone())
            .unwrap();
        assert_eq!(current.texture_streaming_layout(), &layout);
        assert_eq!(current.particle_layout(), &particles);
        assert_eq!(current.scene_post_layout(), base.scene_post_layout());
        let passes = current.passes();
        for pass in [
            ParticleSimulation,
            ParticleCompact,
            ParticleDraw,
            AuthorScenePost,
        ] {
            assert_eq!(
                passes.iter().filter(|&&p| p == pass).count(),
                1,
                "{pass:?} {passes:?}"
            );
        }
        if !layout.writes().is_empty() {
            assert_eq!(passes.iter().filter(|&&p| p == SceneUpload).count(), 1);
        } else {
            assert_eq!(passes, base.passes());
        }
    }
}

#[test]
#[ignore = "显式测量生产图重建的 CPU 成本，单位 ns"]
fn measure_weather_rebuild() {
    let config = ProductionRendererConfig::default();
    let graph = with_post(config);
    for round in 0..12 {
        let start = std::time::Instant::now();
        for i in 0..512 {
            let next = graph
                .clone()
                .with_weather_buffers(config, Some(i + 1), None)
                .unwrap();
            assert_eq!(std::hint::black_box(next.passes()), graph.passes());
        }
        println!(
            "weather round={round} ns={}",
            start.elapsed().as_nanos() / 512
        );
    }
}

#[test]
fn actual_scene_post_reads_resolved_depth_and_becomes_bloom_tone_source() {
    let config = ProductionRendererConfig::default();
    let post = with_post(config);
    let (graph, mapped) = post.rebuild_resources(config).unwrap();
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
