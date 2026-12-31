//! 后处理实际颜色域与访问：可选Tone感知附件→FXAA，Disabled保持原直接入口。
use super::{assembly::add_pass, resources, ProductionPass};
use crate::{production::SpatialAaMode, AccessMode, PassId, RenderGraph, ResourceType};

pub(super) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    attachments: resources::Attachments,
    bloom: bool,
    mode: SpatialAaMode,
) {
    if bloom {
        let (a, b) = (attachments.bloom_a, attachments.bloom_b);
        for (pass, input, output) in [
            (ProductionPass::BloomExtract, attachments.hdr, a),
            (ProductionPass::BloomBlurHorizontal, a, b),
            (ProductionPass::BloomBlurVertical, b, a),
        ] {
            add_pass(
                graph,
                mapped,
                pass,
                vec![(input, AccessMode::Read)],
                vec![(output, AccessMode::Write)],
            );
        }
    }
    let color_inputs = vec![
        (attachments.hdr, AccessMode::Read),
        (attachments.bloom_a, AccessMode::Read),
    ];
    if mode == SpatialAaMode::Disabled {
        let mut inputs = color_inputs;
        // Load是宿主既有UI/颜色的真实读取；不把外部输出声明为内部瞬时资源。
        inputs.push((attachments.output, AccessMode::Read));
        add_pass(
            graph,
            mapped,
            ProductionPass::Tonemap,
            inputs,
            vec![(attachments.output, AccessMode::ReadWrite)],
        );
    } else {
        let perceptual = resources::resource(
            graph,
            "spatial_aa_perceptual_color",
            ResourceType::RenderTarget,
            true,
        );
        add_pass(
            graph,
            mapped,
            ProductionPass::Tonemap,
            color_inputs.clone(),
            vec![(perceptual, AccessMode::Write)],
        );
        // CAD使用原HDR/Bloom直接Tone；其它Canvas读感知附件，均由同一输出Pass合成。
        let mut inputs = color_inputs;
        inputs.extend([
            (perceptual, AccessMode::Read),
            (attachments.output, AccessMode::Read),
        ]);
        add_pass(
            graph,
            mapped,
            ProductionPass::SpatialAa,
            inputs,
            vec![(attachments.output, AccessMode::ReadWrite)],
        );
    }
}
