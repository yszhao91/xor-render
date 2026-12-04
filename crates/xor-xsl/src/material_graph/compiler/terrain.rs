//! 地表首版规则只有可编辑的typed常量参数，完整冷校验后GPU无需逐帧检查作者合同。
use super::*;
pub(super) fn validate(graph: &MaterialGraph) -> XorResult<()> {
    let value = |id: u32| {
        graph.nodes.iter().find(|n| n.id == id).and_then(|n| {
            if let MaterialGraphOperation::Constant { value } = n.operation {
                Some(value)
            } else {
                None
            }
        })
    };
    for node in &graph.nodes {
        match &node.operation {
            MaterialGraphOperation::TerrainColorVariation {
                scales_m,
                strengths,
                ..
            } => {
                let (
                    Some(MaterialGraphValue::Vec2(scales_m)),
                    Some(MaterialGraphValue::Vec2(strengths)),
                ) = (value(*scales_m), value(*strengths))
                else {
                    return Err(error("地表颜色变化尺度和强度须为Vec2常量"));
                };
                TerrainColorVariation {
                    scales_m,
                    strengths,
                }
                .validate()?;
            }
            MaterialGraphOperation::TerrainWeights {
                slope,
                height,
                macro_scale,
            } => {
                let Some(MaterialGraphValue::Vec2(s)) = value(*slope) else {
                    return Err(error("地表斜坡范围必须是Vec2常量"));
                };
                let Some(MaterialGraphValue::Vec2(h)) = value(*height) else {
                    return Err(error("地表高度范围必须是Vec2常量"));
                };
                let Some(MaterialGraphValue::Scalar(m)) = value(*macro_scale) else {
                    return Err(error("地表宏观尺度必须是Scalar常量"));
                };
                if s[0] < 0. || s[1] > 1. || s[0] >= s[1] || h[0] >= h[1] || m <= 0. || m > 100000.
                {
                    return Err(error("地表斜坡/高度范围或宏观尺度无效"));
                }
            }
            MaterialGraphOperation::TerrainSample {
                meters_per_tile, ..
            }
            | MaterialGraphOperation::TerrainArmSample {
                meters_per_tile, ..
            } => {
                let Some(MaterialGraphValue::Vec3(m)) = value(*meters_per_tile) else {
                    return Err(error("地表三层重复尺寸必须是Vec3常量"));
                };
                if m.iter().any(|v| *v <= 0. || *v > 10000.) {
                    return Err(error("地表三层重复尺寸必须在(0,10000]米"));
                }
            }
            _ => (),
        }
    }
    Ok(())
}
