//! 环境版本冷生成/共享DFG/Ready与Legacy的真实访问区别。
use super::*;
use crate::{AccessMode, ResourceType};

#[test]
fn environment_cook_precedes_fragment_and_shared_dfg_has_no_false_writer() {
    for dfg_required in [false, true] {
        let state = EnvironmentGraphState::Cook { dfg_required };
        let config = ProductionRendererConfig::default();
        let (graph, _) = assembly::build(config, state);
        let compiled = CompiledProductionGraph::compile_with_environment(config, state).unwrap();
        let at = |pass| compiled.passes().iter().position(|p| *p == pass).unwrap();
        assert!(at(ProductionPass::EnvironmentCook) < at(ProductionPass::HdrForward));
        let cook = graph
            .passes()
            .find(|p| p.name == "EnvironmentCook")
            .unwrap();
        let hdr = graph.passes().find(|p| p.name == "HdrForward").unwrap();
        for name in [
            "environment_diffuse_cube",
            "environment_prefilter_cube",
            "environment_dfg",
            "environment_source_cube",
        ] {
            let resource = graph.resources().find(|r| r.name == name).unwrap();
            assert_eq!(resource.resource_type, ResourceType::Texture);
            assert!(hdr.inputs.contains(&(resource.id, AccessMode::Read)));
            let written = cook.outputs.contains(&(resource.id, AccessMode::Write));
            assert_eq!(written, name != "environment_dfg" || dfg_required);
            assert_eq!(resource.transient, written);
            // 共享DFG只被HDR采样，实际Cook无需读它。
            assert!(cook.inputs.iter().all(|(id, _)| *id != resource.id));
        }
        for name in [
            "environment_projection_radiance",
            "environment_projection_directions",
        ] {
            let resource = graph.resources().find(|r| r.name == name).unwrap();
            assert_eq!(resource.resource_type, ResourceType::Texture);
            assert!(resource.transient);
            assert!(cook.outputs.contains(&(resource.id, AccessMode::Write)));
            assert!(hdr.inputs.iter().all(|(id, _)| *id != resource.id));
        }
        assert!(graph.topological_sort().is_ok());
    }
}

#[test]
fn ready_and_fallback_sample_external_resources_without_compute_or_scratch() {
    for state in [
        EnvironmentGraphState::Ready,
        EnvironmentGraphState::Fallback,
    ] {
        let (graph, _) = assembly::build(ProductionRendererConfig::default(), state);
        assert!(graph.passes().all(|p| p.name != "EnvironmentCook"));
        assert!(graph
            .resources()
            .filter(|r| r.name.starts_with("environment_"))
            .all(|r| !r.transient));
        assert!(graph.resources().all(|r| !matches!(
            r.name.as_str(),
            "environment_panorama"
                | "environment_recipe_parameters"
                | "environment_projection_radiance"
                | "environment_projection_directions"
        )));
        let source = graph
            .resources()
            .find(|r| r.name == "environment_source_cube");
        assert_eq!(source.is_some(), state == EnvironmentGraphState::Ready);
        if let Some(source) = source {
            let hdr = graph.passes().find(|p| p.name == "HdrForward").unwrap();
            assert!(hdr.inputs.contains(&(source.id, AccessMode::Read)));
        }
        assert!(graph.topological_sort().is_ok());
    }
}

#[test]
fn legacy_shader_graph_does_not_claim_unbound_environment_sampling() {
    let (graph, _) = assembly::build(
        ProductionRendererConfig::default(),
        EnvironmentGraphState::Legacy,
    );
    assert!(graph
        .resources()
        .all(|r| !r.name.starts_with("environment_")));
}
