//! 显式空间维护策略；默认只refit，后台重整不是另一份场景权威。
use serde::{Deserialize, Serialize};

/// 序号由项目与运行包共同保存；不根据未经测量的启发式自动开启。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialMaintenanceMode {
    #[default]
    RefitOnly,
    Incremental,
}
impl SpatialMaintenanceMode {
    /// 项目设置的唯一规范名字。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RefitOnly => "RefitOnly",
            Self::Incremental => "Incremental",
        }
    }
}
impl std::str::FromStr for SpatialMaintenanceMode {
    type Err = xor_base::XorError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "RefitOnly" => Ok(Self::RefitOnly),
            "Incremental" => Ok(Self::Incremental),
            _ => Err(xor_base::XorError::message(
                "空间维护模式只能为RefitOnly或Incremental",
            )),
        }
    }
}

/// 每实际帧最多处理的重整项、触发阈值和保守根节点粗筛开关。
/// 原refit仍必须立即保证当前bounds正确；工作项不是毫秒或收益保证。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpatialMaintenanceSettings {
    pub work_items_per_frame: u32,
    pub changed_sources_before_rebuild: u32,
    pub root_area_growth: f32,
    pub cpu_coarse_culling: bool,
}
impl Default for SpatialMaintenanceSettings {
    fn default() -> Self {
        Self {
            work_items_per_frame: 8192,
            changed_sources_before_rebuild: 4096,
            root_area_growth: 2.0,
            cpu_coarse_culling: true,
        }
    }
}
impl SpatialMaintenanceSettings {
    /// 关闭模式也验证并保存休眠作者预设，不能sanitize掉非法值。
    pub fn validate(self) -> xor_base::XorResult<()> {
        if !(512..=1_048_576).contains(&self.work_items_per_frame) {
            return Err(xor_base::XorError::message(
                "空间维护每帧工作项必须在512到1048576之间",
            ));
        }
        if !(1..=1_048_576).contains(&self.changed_sources_before_rebuild) {
            return Err(xor_base::XorError::message(
                "空间维护变更阈值必须在1到1048576之间",
            ));
        }
        if !self.root_area_growth.is_finite() || !(1.25..=64.0).contains(&self.root_area_growth) {
            return Err(xor_base::XorError::message(
                "空间根面积增长阈值必须有限且在1.25到64之间",
            ));
        }
        Ok(())
    }
}
