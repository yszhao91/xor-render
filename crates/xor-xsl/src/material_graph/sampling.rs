//! 地表图的单一投影策略和物理纹理查询预算。
use super::MaterialGraphOperation;
use serde::{Deserialize, Serialize};

/// 每张地表图统一应用一种采样，保持颜色、法线、ARM 和微高度逐点配准。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerrainSampling {
    #[default]
    Periodic,
    Stochastic,
}

impl TerrainSampling {
    /// 可直接用于地表程序特化。
    pub fn is_stochastic(self) -> bool {
        self == Self::Stochastic
    }

    /// 旧资产缺省使用周期平铺，序列化时省略此值以保留既有身份。
    pub fn is_periodic(&self) -> bool {
        *self == Self::Periodic
    }
}

// 原图最多 32 次基础查询；三层 PBR 的 27 次查询可各增加两个随机相位。
const BASE_LIMIT: usize = 32;
pub(super) const PHYSICAL_LIMIT: usize = BASE_LIMIT + 2 * 27;

#[derive(Default)]
pub(super) struct SampleBudget {
    base: usize,
    pub physical: usize,
}

impl SampleBudget {
    pub fn count<'a>(
        ops: impl Iterator<Item = &'a MaterialGraphOperation>,
        sampling: TerrainSampling,
    ) -> Self {
        let mut budget = Self::default();
        for op in ops {
            let base = op.texture_sample_cost();
            budget.base += base;
            budget.physical += if sampling.is_stochastic() && op.terrain_texture_slot().is_some() {
                base * 3
            } else {
                base
            };
        }
        budget
    }

    pub fn accepts(&self, extra: usize, limit: usize) -> bool {
        self.base
            .checked_add(extra)
            .is_some_and(|n| n <= BASE_LIMIT)
            && self
                .physical
                .checked_add(extra)
                .is_some_and(|n| n <= limit.min(PHYSICAL_LIMIT))
    }
}
