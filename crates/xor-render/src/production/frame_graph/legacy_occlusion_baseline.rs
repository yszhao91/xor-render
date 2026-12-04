//! 按真实生产 Pass 装配资源读写；关闭效果仍声明 Shader 实际读取的持久回退。

use super::{resources, EnvironmentGraphState, ProductionPass, ProductionRendererConfig};
use crate::{AccessMode, PassDesc, PassId, RenderGraph, ResourceId, ResourceType};

#[cfg(test)]
pub(super) fn build(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    build_batch(config, environment, None)
}

pub(super) fn build_batch(
    config: ProductionRendererConfig,
    environment: EnvironmentGraphState,
    batch: Option<&super::EnvironmentBatchGraphPlan>,
) -> (RenderGraph, Vec<(PassId, ProductionPass)>) {
    let config = config.sanitized();
    let mut graph = RenderGraph::new();
    let shadows = super::shadows::import(&mut graph, &[], config.shadows_enabled());
    let attachments = resources::attachments(
        &mut graph,
        config.bloom.enabled,
        crate::production::SceneMsaaMode::Disabled,
        shadows,
    );
    let mut mapped = Vec::new();
    let light_rows =
        resources::resource(&mut graph, "local_light_rows", ResourceType::Buffer, false);
    let light_tiles = resources::resource(
        &mut graph,
        "local_light_tile_masks",
        ResourceType::Buffer,
        false,
    );
    let visible = resources::resource(
        &mut graph,
        "visible_instance_ids",
        ResourceType::Buffer,
        true,
    );
    let indirect = resources::resource(
        &mut graph,
        "indexed_indirect_arguments",
        ResourceType::Buffer,
        true,
    );
    if config.gpu_visibility {
        let mut inputs = [
            "world_object_bounds",
            "draw_object_refs",
            "object_identity_meta",
            "draw_bin_catalog",
        ]
        .map(|name| {
            (
                resources::resource(&mut graph, name, ResourceType::Buffer, false),
                AccessMode::Read,
            )
        })
        .to_vec();
        if config.gpu_spatial_visibility {
            inputs.push((
                resources::resource(
                    &mut graph,
                    "spatial_nodes_and_permutation",
                    ResourceType::Buffer,
                    false,
                ),
                AccessMode::Read,
            ));
        }
        let scratch = resources::resource(
            &mut graph,
            "visibility_prefix_and_counters",
            ResourceType::Buffer,
            true,
        );
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::GpuVisibility,
            inputs,
            vec![
                (visible, AccessMode::Write),
                (indirect, AccessMode::Write),
                (scratch, AccessMode::Write),
            ],
        );
    }
    if config.gpu_local_lights {
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::LocalLightTiles,
            vec![(light_rows, AccessMode::Read)],
            vec![(light_tiles, AccessMode::Write)],
        );
    }
    if config.shadows_enabled() {
        add_pass(
            &mut graph,
            &mut mapped,
            ProductionPass::ShadowMap,
            vec![],
            vec![(attachments.shadows[0], AccessMode::Write)],
        );
    }
    let mut hdr_inputs = if let Some(batch) = batch {
        super::bounded::attach(&mut graph, &mut mapped, batch)
    } else {
        super::environment::attach(&mut graph, &mut mapped, environment)
    };
    hdr_inputs.push((attachments.shadows[0], AccessMode::Read));
    if config.gpu_visibility {
        hdr_inputs.extend([(visible, AccessMode::Read), (indirect, AccessMode::Read)]);
    }
    if config.gpu_local_lights {
        hdr_inputs.extend([
            (light_rows, AccessMode::Read),
            (light_tiles, AccessMode::Read),
        ]);
    }
    add_pass(
        &mut graph,
        &mut mapped,
        ProductionPass::HdrForward,
        hdr_inputs,
        vec![
            (attachments.hdr, AccessMode::Write),
            (attachments.depth, AccessMode::Write),
        ],
    );
    if config.bloom.enabled {
        for (pass, input, output) in [
            (
                ProductionPass::BloomExtract,
                attachments.hdr,
                attachments.bloom_a,
            ),
            (
                ProductionPass::BloomBlurHorizontal,
                attachments.bloom_a,
                attachments.bloom_b,
            ),
            (
                ProductionPass::BloomBlurVertical,
                attachments.bloom_b,
                attachments.bloom_a,
            ),
        ] {
            add_pass(
                &mut graph,
                &mut mapped,
                pass,
                vec![(input, AccessMode::Read)],
                vec![(output, AccessMode::Write)],
            );
        }
    }
    add_pass(
        &mut graph,
        &mut mapped,
        ProductionPass::Tonemap,
        vec![
            (attachments.hdr, AccessMode::Read),
            (attachments.bloom_a, AccessMode::Read),
            // Load保留宿主已写的画面；输出内容也是实际读取的外部输入。
            (attachments.output, AccessMode::Read),
        ],
        vec![(attachments.output, AccessMode::ReadWrite)],
    );
    (graph, mapped)
}

pub(super) fn add_pass(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    pass: ProductionPass,
    inputs: Vec<(ResourceId, AccessMode)>,
    outputs: Vec<(ResourceId, AccessMode)>,
) {
    let id = graph.add_pass(PassDesc {
        id: PassId::new(0),
        name: format!("{pass:?}"),
        inputs,
        outputs,
    });
    mapped.push((id, pass));
}
