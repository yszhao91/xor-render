//! 微高度来自同一ARM采样节点；严格冷合同禁止重复采样或近似参数配对。
use super::*;
use MaterialGraphOperation as Op;
pub(super) fn validate(graph: &MaterialGraph) -> XorResult<()> {
    let operation = |id: u32| {
        graph
            .nodes
            .iter()
            .find(|n| n.id == id)
            .map(|n| &n.operation)
    };
    let scalar = |id: u32| match operation(id) {
        Some(Op::Constant {
            value: MaterialGraphValue::Scalar(v),
        }) => Some(*v),
        _ => None,
    };
    for node in &graph.nodes {
        match &node.operation {
            Op::TerrainArmSample { layer, .. } if *layer > 2 => {
                return Err(error("微高度ARM采样层只能是0、1、2"));
            }
            Op::TerrainHeightWeights {
                arm_samples,
                strength,
                transition,
                ..
            } => {
                samples(graph, arm_samples)?;
                if scalar(*strength).is_none_or(|v| !(0.0..=1.0).contains(&v))
                    || scalar(*transition).is_none_or(|v| !(0.00001..=1.0).contains(&v))
                {
                    return Err(error("微高度强度必须为[0,1]常量，过渡必须为[1e-5,1]常量"));
                }
            }
            Op::TerrainArmBlend {
                weights,
                arm_samples,
            } => match operation(*weights) {
                Some(Op::TerrainHeightWeights {
                    arm_samples: original,
                    ..
                }) if original == arm_samples => (),
                _ => return Err(error("ARM融合必须复用同一微高度权重的三个采样节点")),
            },
            Op::TerrainSample {
                slot,
                weights,
                meters_per_tile,
                gutter_fraction,
            } => {
                if let Some(Op::TerrainHeightWeights { arm_samples, .. }) = operation(*weights) {
                    let (meters, border) = samples(graph, arm_samples)?;
                    if *slot == MaterialGraphTextureSlot::MetallicRoughness {
                        return Err(error("微高度ARM必须引用TerrainArmBlend，不得再次采样"));
                    }
                    if *meters_per_tile != meters || gutter_fraction.to_bits() != border.to_bits() {
                        return Err(error("微高度PBR采样须与ARM复用相同米制节点及精确边框参数"));
                    }
                }
            }
            _ => (),
        }
    }
    Ok(())
}
fn samples(graph: &MaterialGraph, ids: &[u32; 3]) -> XorResult<(u32, f32)> {
    let mut common = None;
    for (layer, id) in ids.iter().enumerate() {
        let Some(Op::TerrainArmSample {
            layer: actual,
            meters_per_tile,
            gutter_fraction,
        }) = graph
            .nodes
            .iter()
            .find(|n| n.id == *id)
            .map(|n| &n.operation)
        else {
            return Err(error("微高度必须直接引用三个正式TerrainArmSample节点"));
        };
        if usize::from(*actual) != layer {
            return Err(error("微高度ARM采样必须按0、1、2层顺序引用"));
        }
        let pair = (*meters_per_tile, *gutter_fraction);
        if common.is_some_and(|(m, b): (u32, f32)| m != pair.0 || b.to_bits() != pair.1.to_bits()) {
            return Err(error("三个微高度ARM层须复用相同米制节点及精确边框参数"));
        }
        common = Some(pair);
    }
    common.ok_or_else(|| error("微高度采样缺失"))
}
