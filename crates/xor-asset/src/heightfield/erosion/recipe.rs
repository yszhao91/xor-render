//! 算法版本与冷米制度量；不存WorldTRS/来源高度副本/第二TerrainDomain。
use super::super::payload::invalid;
use serde::{Deserialize, Serialize};
use xor_base::XorResult;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldErosionRecipe {
    pub version: u32,
    /// 相邻高度样本的X/Z米制距离。矩形图每轴独立，不能用像素数猜米数。
    pub sample_spacing_m: [f32; 2],
    /// 一个源高度单位对应的米数；结果仍存回原高度单位。
    pub height_unit_m: f32,
    pub thermal: Option<HeightfieldThermalErosion>,
    pub hydraulic: Option<HeightfieldHydraulicErosion>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldThermalErosion {
    pub iterations: u32,
    pub talus_angle_degrees: f32,
    pub relaxation: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightfieldHydraulicErosion {
    pub iterations: u32,
    pub timestep_seconds: f32,
    pub rainfall_m_per_second: f32,
    pub evaporation_per_second: f32,
    /// 经验输沙容量系数（秒/米），不宣称真实土壤或气候标定。
    pub capacity_seconds_per_meter: f32,
    pub erosion_per_second: f32,
    pub deposition_per_second: f32,
}
impl Default for HeightfieldThermalErosion {
    fn default() -> Self {
        Self {
            iterations: 16,
            talus_angle_degrees: 33.,
            relaxation: 0.5,
        }
    }
}
impl Default for HeightfieldHydraulicErosion {
    fn default() -> Self {
        Self {
            iterations: 16,
            timestep_seconds: 0.05,
            rainfall_m_per_second: 0.02,
            evaporation_per_second: 0.05,
            capacity_seconds_per_meter: 8.,
            erosion_per_second: 2.,
            deposition_per_second: 2.,
        }
    }
}
impl Default for HeightfieldErosionRecipe {
    fn default() -> Self {
        Self {
            version: 1,
            sample_spacing_m: [1.; 2],
            height_unit_m: 1.,
            thermal: Some(Default::default()),
            hydraulic: None,
        }
    }
}
impl HeightfieldErosionRecipe {
    /// 显式阶段/单位/版本准入；无自动夹值，无附加噪声冒充侵蚀。
    pub fn validate(&self) -> XorResult<()> {
        if self.version != 1 || (self.thermal.is_none() && self.hydraulic.is_none()) {
            return Err(invalid("侵蚀版本或阶段无效"));
        }
        for spacing in self.sample_spacing_m {
            check(spacing, 0.01, 1_000_000., "侵蚀样本米制步长")?;
        }
        check(self.height_unit_m, 0.001, 1_000_000., "侵蚀高度米制比例")?;
        if let Some(t) = &self.thermal {
            iterations(t.iterations)?;
            check(t.talus_angle_degrees, 0., 89., "热侵蚀休止角")?;
            check(t.relaxation, 0., 1., "热侵蚀松弛比例")?;
        }
        if let Some(h) = &self.hydraulic {
            iterations(h.iterations)?;
            check(h.timestep_seconds, 0.001, 0.1, "水力时间步")?;
            check(h.rainfall_m_per_second, 0., 1., "雨水米制速率")?;
            check(h.evaporation_per_second, 0., 10., "蒸发速率")?;
            check(h.capacity_seconds_per_meter, 0., 100., "输沙经验系数")?;
            check(h.erosion_per_second, 0., 10., "侵蚀速率")?;
            check(h.deposition_per_second, 0., 10., "沉积速率")?;
        }
        Ok(())
    }
}
fn iterations(n: u32) -> XorResult<()> {
    if !(1..=256).contains(&n) {
        Err(invalid("侵蚀迭代数须在1..256"))
    } else {
        Ok(())
    }
}
fn check(v: f32, min: f32, max: f32, label: &str) -> XorResult<()> {
    if !v.is_finite() || !(min..=max).contains(&v) {
        Err(invalid(label))
    } else {
        Ok(())
    }
}
