//! 局部灯作者阴影设置；缺字段保持关闭，不修改方向阴影配置。
/// 单灯请求；实际调度受整帧八族、四十八面及原全活预算共同约束。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CanvasLocalShadowSettings {
    /// 仅Point/Spot启用局部阴影；默认关闭。
    pub enabled: bool,
    /// 有限分辨率：128、256、512、1024；同数组实际采用选中灯的最大值。
    pub resolution: u32,
    /// 八族容量的稳定选择优先级；同优先级保原灯源序。
    pub priority: u8,
}
impl Default for CanvasLocalShadowSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            resolution: 512,
            priority: 0,
        }
    }
}
impl CanvasLocalShadowSettings {
    /// 严格保留关闭后的作者参数，不能用关闭吞掉非法分辨率。
    pub fn validate(self) -> Result<(), &'static str> {
        if !matches!(self.resolution, 128 | 256 | 512 | 1024) {
            return Err("局部阴影分辨率必须是128、256、512或1024");
        }
        Ok(())
    }
    /// 旧Scene JSON不增加默认字段，显式关闭但非默认参数仍保存。
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
