//! 空间AA颜色依赖和宿主内容读取合同；不以CPU图排序证明GPU画质。
use super::{assembly, EnvironmentGraphState, ProductionPass};
use crate::{
    production::{ProductionRendererConfig, SpatialAaMode},
    AccessMode,
};

#[test]
fn spatial_aa_has_real_tone_color_dependency_and_loads_host_only_at_final_pass() {
    let config = ProductionRendererConfig {
        spatial_aa: SpatialAaMode::Fxaa,
        ..Default::default()
    };
    let (graph, _) = assembly::build(config, EnvironmentGraphState::Legacy);
    let color = graph
        .resources()
        .find(|r| r.name == "spatial_aa_perceptual_color")
        .unwrap();
    let output = graph
        .resources()
        .find(|r| r.name == "canvas_output")
        .unwrap();
    assert!(color.transient && !output.transient);
    let tone = graph.passes().find(|p| p.name == "Tonemap").unwrap();
    let aa = graph.passes().find(|p| p.name == "SpatialAa").unwrap();
    assert_eq!(tone.outputs, [(color.id, AccessMode::Write)]);
    assert!(tone.inputs.iter().all(|(id, _)| *id != output.id));
    assert!(aa.inputs.contains(&(color.id, AccessMode::Read)));
    assert!(aa.inputs.contains(&(output.id, AccessMode::Read)));
    assert_eq!(aa.outputs, [(output.id, AccessMode::ReadWrite)]);
    for name in ["hdr_scene", "bloom_a"] {
        let input = graph.resources().find(|r| r.name == name).unwrap();
        assert!(
            aa.inputs.contains(&(input.id, AccessMode::Read)),
            "CAD直接Tone实际读{name}"
        );
    }
    let sorted = graph.topological_sort().unwrap();
    assert!(
        sorted.iter().position(|id| *id == tone.id).unwrap()
            < sorted.iter().position(|id| *id == aa.id).unwrap()
    );
    let compiled = super::CompiledProductionGraph::compile(config).unwrap();
    assert_eq!(compiled.passes().last(), Some(&ProductionPass::SpatialAa));
}

#[test]
fn disabled_spatial_aa_allocates_no_graph_color_or_fxaa_pass() {
    let (graph, _) = assembly::build(
        ProductionRendererConfig::default(),
        EnvironmentGraphState::Legacy,
    );
    assert!(graph
        .resources()
        .all(|r| r.name != "spatial_aa_perceptual_color"));
    assert!(graph.passes().all(|p| p.name != "SpatialAa"));
}
