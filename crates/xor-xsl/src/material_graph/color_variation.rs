//! 地表两档光学变化的尺度与强度合同，供作者配方和节点冷编译共用。
use serde::{Deserialize, Serialize};
use xor_base::{XorError, XorResult};

/// 单调递增的中、远两档世界尺寸（米），每档强度是线性反照率的相对调制幅度。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainColorVariation {
    pub scales_m: [f32; 2],
    pub strengths: [f32; 2],
}

impl TerrainColorVariation {
    /// 与现有世界地表噪声的米制尺度和有限数合同一致。
    pub fn validate(&self) -> XorResult<()> {
        let [meso, macro_m] = self.scales_m;
        if !meso.is_finite()
            || !macro_m.is_finite()
            || !(0.01..macro_m).contains(&meso)
            || macro_m > 100_000.0
            || self.strengths.iter().any(|s| !(0.0..=1.0).contains(s))
        {
            return Err(XorError::message(
                "地表颜色变化须满足0.01米≤中尺度<远尺度≤100000米，两档强度均在0～1",
            ));
        }
        Ok(())
    }
}
