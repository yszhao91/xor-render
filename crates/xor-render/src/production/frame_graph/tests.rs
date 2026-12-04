//! 检查实际装配图的资源描述与访问关系，再保持既有生产执行顺序合同。

use super::*;
use crate::production::{BloomConfig, ShadowQuality};
use crate::{AccessMode, PassDesc, RenderGraph, ResourceDesc, ResourceId, ResourceType};

#[test]
fn default_graph_has_complete_production_order() {
    let graph = CompiledProductionGraph::compile(ProductionRendererConfig::default()).unwrap();
    assert_eq!(
        graph.passes(),
        &[
            ProductionPass::GpuVisibility,
            ProductionPass::LocalLightTiles,
            ProductionPass::ShadowMap,
            ProductionPass::HdrForward,
            ProductionPass::BloomExtract,
            ProductionPass::BloomBlurHorizontal,
            ProductionPass::BloomBlurVertical,
            ProductionPass::Tonemap,
        ]
    );
}

#[test]
fn disabled_features_remove_their_passes() {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: BloomConfig {
            enabled: false,
            ..BloomConfig::default()
        },
        ..ProductionRendererConfig::default()
    };
    let graph = CompiledProductionGraph::compile(config).unwrap();
    assert_eq!(
        graph.passes(),
        &[ProductionPass::HdrForward, ProductionPass::Tonemap]
    );
}

#[test]
fn local_light_tiles_precede_the_hdr_consumer_without_visibility_or_shadows() {
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let graph = CompiledProductionGraph::compile(config).unwrap();
    assert_eq!(
        graph.passes(),
        &[
            ProductionPass::LocalLightTiles,
            ProductionPass::HdrForward,
            ProductionPass::Tonemap,
        ]
    );
}

fn resource_named<'a>(graph: &'a RenderGraph, name: &str) -> &'a ResourceDesc {
    graph.resources().find(|value| value.name == name).unwrap()
}

fn pass_named(graph: &RenderGraph, pass: ProductionPass) -> &PassDesc {
    graph
        .passes()
        .find(|value| value.name == format!("{pass:?}"))
        .unwrap()
}

fn assert_access(accesses: &[(ResourceId, AccessMode)], resource: ResourceId, mode: AccessMode) {
    let actual = accesses
        .iter()
        .filter(|(id, _)| *id == resource)
        .map(|(_, access)| *access)
        .collect::<Vec<_>>();
    assert_eq!(actual, vec![mode], "同资源访问必须唯一且语义准确");
}

#[test]
fn disabled_bloom_samples_one_persistent_black_resource_without_a_graph_writer() {
    let mut config = ProductionRendererConfig::default();
    config.bloom.enabled = false;
    let (graph, _) = assembly::build(config, EnvironmentGraphState::Legacy);
    let black = resource_named(&graph, "bloom_disabled_black");
    assert_eq!(black.resource_type, ResourceType::Texture);
    assert_eq!((black.width, black.height), (Some(1), Some(1)));
    assert!(
        !black.transient,
        "黑回退按持久输入读取，不依赖本图Bloom写入"
    );
    assert!(graph
        .resources()
        .all(|resource| !matches!(resource.name.as_str(), "bloom_a" | "bloom_b")));
    assert_access(
        &pass_named(&graph, ProductionPass::Tonemap).inputs,
        black.id,
        AccessMode::Read,
    );
    assert!(
        graph
            .passes()
            .all(|pass| pass.outputs.iter().all(|(id, _)| *id != black.id)),
        "首次采样零初始化由后端保证，不应伪造生产写入Pass"
    );
    assert!(graph.topological_sort().is_ok());
}

#[test]
fn enabled_bloom_ping_pong_and_tonemap_use_the_actual_declared_resources() {
    let (graph, _) = assembly::build(
        ProductionRendererConfig::default(),
        EnvironmentGraphState::Legacy,
    );
    assert!(graph
        .resources()
        .all(|resource| resource.name != "bloom_disabled_black"));
    let hdr = resource_named(&graph, "hdr_scene");
    let ping = resource_named(&graph, "bloom_a");
    let pong = resource_named(&graph, "bloom_b");
    assert_ne!(ping.id, pong.id);
    for texture in [hdr, ping, pong] {
        assert_eq!(texture.resource_type, ResourceType::RenderTarget);
        assert!(texture.transient);
    }
    for (pass, input, output) in [
        (ProductionPass::BloomExtract, hdr.id, ping.id),
        (ProductionPass::BloomBlurHorizontal, ping.id, pong.id),
        (ProductionPass::BloomBlurVertical, pong.id, ping.id),
    ] {
        let desc = pass_named(&graph, pass);
        assert_access(&desc.inputs, input, AccessMode::Read);
        assert_access(&desc.outputs, output, AccessMode::Write);
    }
    let tonemap = pass_named(&graph, ProductionPass::Tonemap);
    assert_access(&tonemap.inputs, hdr.id, AccessMode::Read);
    assert_access(&tonemap.inputs, ping.id, AccessMode::Read);
    assert!(tonemap.inputs.iter().all(|(id, _)| *id != pong.id));
    assert!(graph.topological_sort().is_ok());
}

#[test]
fn host_output_is_external_and_tonemap_declares_load_preservation_in_both_modes() {
    for bloom in [false, true] {
        let mut config = ProductionRendererConfig::default();
        config.bloom.enabled = bloom;
        let (graph, _) = assembly::build(config, EnvironmentGraphState::Legacy);
        let output = resource_named(&graph, "canvas_output");
        assert_eq!(output.resource_type, ResourceType::RenderTarget);
        assert!(!output.transient, "宿主输出不属于内部瞬时附件分配");
        assert_eq!(
            (output.width, output.height, output.size),
            (None, None, None)
        );
        let tonemap = pass_named(&graph, ProductionPass::Tonemap);
        assert_access(&tonemap.inputs, output.id, AccessMode::Read);
        assert_access(&tonemap.outputs, output.id, AccessMode::ReadWrite);
        assert!(
            graph
                .passes()
                .filter(|pass| pass.id != tonemap.id)
                .all(|pass| { pass.outputs.iter().all(|(id, _)| *id != output.id) }),
            "Tonemap读取的是外部已有内容，不依赖虚构的内部首写"
        );
        assert!(graph.topological_sort().is_ok());
    }
}
