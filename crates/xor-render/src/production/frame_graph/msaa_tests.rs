//! HDR自动resolve的真实图依赖；不以图声明推导GPU画质或硬件支持。
use super::{EnvironmentGraphState, ProductionPass, assembly};
use crate::{
    AccessMode,
    production::{ProductionRendererConfig, SceneMsaaMode, SpatialAaMode},
};

#[test]
fn multisampled_hdr_and_depth_are_written_in_forward_and_post_reads_resolved_hdr() {
    for mode in [
        SceneMsaaMode::Msaa4x,
        SceneMsaaMode::Msaa4xSampledPbr,
        SceneMsaaMode::Msaa4xSampleShading,
    ] {
        assert_eq!(mode.sample_count(), 4);
        verify_forward_resolve(mode);
    }
}

fn verify_forward_resolve(mode: SceneMsaaMode) {
    for bloom in [false, true] {
        for spatial_aa in [SpatialAaMode::Disabled, SpatialAaMode::Fxaa] {
            let config = ProductionRendererConfig {
                scene_msaa: mode,
                bloom: crate::production::BloomConfig {
                    enabled: bloom,
                    ..Default::default()
                },
                spatial_aa,
                ..Default::default()
            };
            let (graph, _) = assembly::build(config, EnvironmentGraphState::Legacy);
            let resource = |name| graph.resources().find(|r| r.name == name).unwrap().id;
            let resolved = resource("hdr_scene");
            let color_msaa = resource("hdr_scene_msaa");
            let depth_msaa = resource("scene_depth_msaa");
            let forward = graph.passes().find(|p| p.name == "HdrForward").unwrap();
            for id in [resolved, color_msaa, depth_msaa] {
                assert!(forward.outputs.contains(&(id, AccessMode::Write)));
            }
            assert!(graph.resources().all(|r| r.name != "scene_depth"));
            for pass in graph.passes().filter(|p| p.name != "HdrForward") {
                assert!(
                    pass.inputs
                        .iter()
                        .chain(&pass.outputs)
                        .all(|(id, _)| *id != color_msaa && *id != depth_msaa)
                );
            }
            let tone = graph.passes().find(|p| p.name == "Tonemap").unwrap();
            assert!(tone.inputs.contains(&(resolved, AccessMode::Read)));
            if bloom {
                let extract = graph.passes().find(|p| p.name == "BloomExtract").unwrap();
                assert!(extract.inputs.contains(&(resolved, AccessMode::Read)));
            }
            let compiled = super::CompiledProductionGraph::compile(config).unwrap();
            assert_eq!(compiled.scene_msaa_mode(), mode);
            assert!(compiled.hdr_automatic_resolve());
            assert_eq!(
                compiled
                    .passes()
                    .iter()
                    .filter(|p| **p == ProductionPass::HdrForward)
                    .count(),
                1
            );
            assert!(graph.passes().all(|p| !p.name.contains("Resolve")));
        }
    }
}

#[test]
fn disabled_msaa_preserves_single_sample_roles_and_original_pass_sequence() {
    let config = ProductionRendererConfig::default();
    assert_eq!(config.scene_msaa, SceneMsaaMode::Disabled);
    let (graph, _) = assembly::build(config, EnvironmentGraphState::Legacy);
    assert!(graph.resources().all(|r| !r.name.ends_with("_msaa")));
    assert!(graph.resources().any(|r| r.name == "scene_depth"));
    let compiled = super::CompiledProductionGraph::compile(config).unwrap();
    assert_eq!(compiled.scene_msaa_mode().sample_count(), 1);
    assert!(!compiled.hdr_automatic_resolve());
}
