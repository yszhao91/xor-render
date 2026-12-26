//! 在已验证的图上证明 ARM 样本只受同一通道的高度权重控制。
//! 仅产生采样许可，不改作者节点、输出或传给其它消费者的图。
use super::{fields, ProgramConsumer};
use xor_asset::{CompiledMaterialGraph, MaterialGraphOperation as Op};

/// 返回每个可裁剪样本依赖的基础权重节点和分量。未知用途、提前采样、直接输出均完整取样。
pub(super) fn gates(
    graph: &CompiledMaterialGraph,
    reachable: &[bool],
    consumer: ProgramConsumer,
) -> Vec<Option<(u32, usize)>> {
    let code = graph.instructions();
    let mut result = vec![None; code.len()];
    let mut blocked = vec![false; code.len()];
    for field in fields::fields(consumer) {
        if let Some(n) = graph.outputs().node(field.surface.expect("表面字段").field) {
            blocked[n as usize] = true;
        }
    }
    for (node, instruction) in code.iter().enumerate() {
        if !reachable[node] {
            continue;
        }
        let (weights, samples) = match &instruction.operation {
            Op::TerrainHeightWeights {
                weights,
                arm_samples,
                ..
            } => (*weights, arm_samples),
            Op::TerrainArmBlend {
                weights,
                arm_samples,
            } => {
                // 只有采用同一高度混合结果，且样本顺序也一致时才允许省去 RGB 读取。
                if let Op::TerrainHeightWeights {
                    arm_samples: src, ..
                } = &code[*weights as usize].operation
                {
                    if src == arm_samples {
                        continue;
                    }
                }
                for &sample in arm_samples {
                    blocked[sample as usize] = true;
                }
                continue;
            }
            other => {
                for n in other.references() {
                    blocked[n as usize] = true;
                }
                continue;
            }
        };
        for (component, &sample) in samples.iter().enumerate() {
            let i = sample as usize;
            if weights >= sample
                || !matches!(code[weights as usize].operation, Op::TerrainWeights { .. })
                || !matches!(code[i].operation, Op::TerrainArmSample { .. })
            {
                blocked[i] = true;
            }
            let gate = (weights, component);
            if result[i].is_some_and(|prior| prior != gate) {
                blocked[i] = true;
            }
            result[i] = Some(gate);
        }
    }
    for (slot, blocked) in result.iter_mut().zip(blocked) {
        if blocked {
            *slot = None;
        }
    }
    result
}
