//! 材质TerrainWeights的宏观基质语义，CPU/GPU共享参数与固定规则。
//! 不采纹理、不拥有Editor/GPU/World，不替代下游view相关微高度权重。
use crate::{CompiledMaterialGraph, MaterialGraphOperation as O, MaterialGraphValue as V};
use xor_base::{XorError, XorResult};
mod noise;
mod shader;
#[cfg(test)]
mod tests;
pub use shader::terrain_substrate_shader_library;

pub const TERRAIN_SUBSTRATE_SEMANTICS_VERSION: u32 = 1;
pub(super) const SOIL_RANGE: [f32; 2] = [0.25, 0.75];
pub(super) const NOISE_BLEND: [f32; 2] = [0.7, 0.3];
pub(super) const DETAIL_SCALE: f32 = 0.37;
pub(super) const DETAIL_OFFSET: f32 = 17.3;
pub(super) const HASH_STATE: [u32; 2] = [747_796_405, 2_891_336_453];
pub(super) const HASH_WORD: u32 = 277_803_737;

/// 从同次成功编译图冻结三个常量；同一可达图有多个规则时明确拒绝。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainSubstrateRuleV1 {
    pub slope: [f32; 2],
    pub height: [f32; 2],
    pub macro_scale: f32,
}
impl TerrainSubstrateRuleV1 {
    /// 只读原IR，不能重读recipe sidecar或按材质/层名字猜参数。
    pub fn from_compiled(graph: &CompiledMaterialGraph) -> XorResult<Self> {
        let mut found = None;
        let value = |id: u32| {
            graph.instructions().get(id as usize).and_then(|i| {
                if let O::Constant { value } = i.operation {
                    Some(value)
                } else {
                    None
                }
            })
        };
        for instruction in graph.instructions() {
            let O::TerrainWeights {
                slope,
                height,
                macro_scale,
            } = instruction.operation
            else {
                continue;
            };
            if found.is_some() {
                return Err(error("共享基质只接受唯一可达TerrainWeights规则"));
            }
            let (Some(V::Vec2(slope)), Some(V::Vec2(height)), Some(V::Scalar(macro_scale))) =
                (value(slope), value(height), value(macro_scale))
            else {
                return Err(error("共享基质参数必须来自原编译图的真实常量"));
            };
            let rule = Self {
                slope,
                height,
                macro_scale,
            };
            rule.validate()?;
            found = Some(rule);
        }
        found.ok_or_else(|| error("实际材质图没有可达TerrainWeights，不能伪造生态权重"))
    }
    pub fn validate(&self) -> XorResult<()> {
        if self
            .slope
            .iter()
            .chain(&self.height)
            .chain(std::iter::once(&self.macro_scale))
            .any(|v| !v.is_finite())
            || self.slope[0] < 0.
            || self.slope[1] > 1.
            || self.slope[0] >= self.slope[1]
            || self.height[0] >= self.height[1]
            || self.macro_scale <= 0.
            || self.macro_scale > 100000.
        {
            return Err(error("共享基质参数未通过原地表常量范围"));
        }
        Ok(())
    }
    /// 输入为规范细材质位置与平滑法线；物理几何法线不能冒充此接口。
    pub fn automatic_weights(
        &self,
        position: [f32; 3],
        smooth_normal: [f32; 3],
    ) -> XorResult<[f32; 3]> {
        self.validate()?;
        if position
            .iter()
            .chain(&smooth_normal)
            .any(|v| !v.is_finite())
        {
            return Err(error("基质frame含非有限值"));
        }
        let length = smooth_normal.iter().map(|v| v * v).sum::<f32>().sqrt();
        if !length.is_finite() || length <= 0. {
            return Err(error("基质平滑法线无法规范化"));
        }
        let rock = smoothstep(self.slope, 1. - (smooth_normal[1] / length).abs())
            .max(smoothstep(self.height, position[1]));
        let coarse = [
            position[0] / self.macro_scale,
            position[2] / self.macro_scale,
        ];
        let detail = [
            position[0] / (self.macro_scale * DETAIL_SCALE) + DETAIL_OFFSET,
            position[2] / (self.macro_scale * DETAIL_SCALE) + DETAIL_OFFSET,
        ];
        let soil = smoothstep(
            SOIL_RANGE,
            NOISE_BLEND[0] * noise::sample(coarse)? + NOISE_BLEND[1] * noise::sample(detail)?,
        );
        Ok([(1. - rock) * (1. - soil), (1. - rock) * soil, rock])
    }
}
/// 唯一作者控制叠加：A0保自动基质，A1为作者三层；不重归一化非法控制数据。
pub fn terrain_substrate_controlled(automatic: [f32; 3], control: [f32; 4]) -> XorResult<[f32; 3]> {
    if automatic
        .iter()
        .chain(&control)
        .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
        || (automatic.iter().sum::<f32>() - 1.).abs() > 8. * f32::EPSILON
        || (control[..3].iter().sum::<f32>() - control[3]).abs() > 3. * f32::EPSILON
    {
        return Err(error("基质/控制权重必须规范且满足RGB预乘和等于A"));
    }
    Ok(std::array::from_fn(|i| {
        automatic[i] * (1. - control[3]) + control[i]
    }))
}
fn smoothstep(range: [f32; 2], value: f32) -> f32 {
    let t = ((value - range[0]) / (range[1] - range[0])).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn error(value: &str) -> XorError {
    XorError::message(value)
}
