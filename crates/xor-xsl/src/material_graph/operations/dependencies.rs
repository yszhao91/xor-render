//! typed节点依赖、重映射与实际纹理计费；不解释作者字符串。
use super::{MaterialGraphOperation, MaterialGraphTextureSlot};
impl MaterialGraphOperation {
    /// 同一节点的最坏实际纹理采样次数；共享依赖节点只计一次，不靠参数近似抵扣。
    pub const fn texture_sample_cost(&self) -> usize {
        match self {
            Self::Sample { .. } => 1,
            Self::TerrainSample { .. } => 9,
            Self::TerrainArmSample { .. } => 3,
            _ => 0,
        }
    }
    /// 三层atlas族的真实纹理槽，驻留准入与GPU代码生成共用。
    pub const fn terrain_texture_slot(&self) -> Option<MaterialGraphTextureSlot> {
        match self {
            Self::TerrainSample { slot, .. } => Some(*slot),
            Self::TerrainArmSample { .. } => Some(MaterialGraphTextureSlot::MetallicRoughness),
            _ => None,
        }
    }

    /// 原作者ID或已重映射IR序号的直接依赖；编译与渲染可达性共用此目录。
    pub fn references(&self) -> Vec<u32> {
        match self {
            Self::TerrainArmSample {
                meters_per_tile, ..
            } => vec![*meters_per_tile],
            Self::TerrainHeightWeights {
                weights,
                arm_samples,
                strength,
                transition,
            } => vec![
                *weights,
                arm_samples[0],
                arm_samples[1],
                arm_samples[2],
                *strength,
                *transition,
            ],
            Self::TerrainArmBlend {
                weights,
                arm_samples,
            } => vec![*weights, arm_samples[0], arm_samples[1], arm_samples[2]],
            Self::TerrainColorVariation {
                color,
                scales_m,
                strengths,
            } => vec![*color, *scales_m, *strengths],
            Self::TerrainWeights {
                slope,
                height,
                macro_scale,
            } => vec![*slope, *height, *macro_scale],
            Self::TerrainSample {
                weights,
                meters_per_tile,
                ..
            } => vec![*weights, *meters_per_tile],
            Self::Sample { uv, .. } => uv.iter().copied().collect(),
            Self::Add { a, b }
            | Self::Subtract { a, b }
            | Self::Multiply { a, b }
            | Self::CompareMask { a, b, .. }
            | Self::Divide { a, b }
            | Self::Dot { a, b } => vec![*a, *b],
            Self::Select {
                mask,
                accept,
                reject,
            } => vec![*mask, *accept, *reject],
            Self::Mix { a, b, factor } => vec![*a, *b, *factor],
            Self::Clamp {
                value,
                minimum,
                maximum,
            } => vec![*value, *minimum, *maximum],
            Self::Swizzle { input, .. } | Self::Splat { input, .. } | Self::Math { input, .. } => {
                vec![*input]
            }
            _ => Vec::new(),
        }
    }
    pub(in crate::material_graph) fn remap(
        &self,
        map: &std::collections::BTreeMap<u32, u32>,
    ) -> Self {
        let mut result = self.clone();
        match &mut result {
            Self::TerrainArmSample {
                meters_per_tile, ..
            } => *meters_per_tile = map[&*meters_per_tile],
            Self::TerrainHeightWeights {
                weights,
                arm_samples,
                strength,
                transition,
            } => {
                *weights = map[&*weights];
                for id in arm_samples {
                    *id = map[&*id];
                }
                *strength = map[&*strength];
                *transition = map[&*transition];
            }
            Self::TerrainArmBlend {
                weights,
                arm_samples,
            } => {
                *weights = map[&*weights];
                for id in arm_samples {
                    *id = map[&*id];
                }
            }
            Self::TerrainColorVariation {
                color,
                scales_m,
                strengths,
            } => {
                *color = map[&*color];
                *scales_m = map[&*scales_m];
                *strengths = map[&*strengths];
            }
            Self::TerrainWeights {
                slope,
                height,
                macro_scale,
            } => {
                *slope = map[&*slope];
                *height = map[&*height];
                *macro_scale = map[&*macro_scale];
            }
            Self::TerrainSample {
                weights,
                meters_per_tile,
                ..
            } => {
                *weights = map[&*weights];
                *meters_per_tile = map[&*meters_per_tile];
            }
            Self::Sample { uv: Some(id), .. } => *id = map[&*id],
            Self::Add { a, b }
            | Self::Subtract { a, b }
            | Self::Multiply { a, b }
            | Self::CompareMask { a, b, .. }
            | Self::Divide { a, b }
            | Self::Dot { a, b } => {
                *a = map[&*a];
                *b = map[&*b];
            }
            Self::Select {
                mask,
                accept,
                reject,
            } => {
                *mask = map[&*mask];
                *accept = map[&*accept];
                *reject = map[&*reject];
            }
            Self::Mix { a, b, factor } => {
                *a = map[&*a];
                *b = map[&*b];
                *factor = map[&*factor];
            }
            Self::Clamp {
                value,
                minimum,
                maximum,
            } => {
                *value = map[&*value];
                *minimum = map[&*minimum];
                *maximum = map[&*maximum];
            }
            Self::Swizzle { input, .. } | Self::Splat { input, .. } | Self::Math { input, .. } => {
                *input = map[&*input]
            }
            _ => (),
        }
        result
    }
}
