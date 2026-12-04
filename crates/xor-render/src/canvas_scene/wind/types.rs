//! 模型局部XZ解析弯曲配方；不复用UV/颜色为植被权重，也不存第二时间权威。
use super::CanvasWindError;

/// 高度加权的内建风动参数；声明关闭时仍严格保存和校验作者值。
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CanvasWindParameters {
    /// 关闭时不生成风动资源；存在的关闭声明仍可保存撤销。
    pub enabled: bool,
    /// 模型局部XZ方向；配方装配稳定归一化，作者原值不被回写。
    pub direction: [f32; 2],
    /// 最大局部横向偏移，零表示真实零位移。
    pub amplitude: f32,
    /// 模型局部Y根部高度；低于该高度的顶点不位移。
    pub root_height: f32,
    /// 从根部到完整风动权重的局部高度，严格为正。
    pub bend_height: f32,
    /// 每秒周期数；零表示仅使用作者固定相位。
    pub frequency_hz: f32,
    /// 作者相位，单位弧度；渲染配方按有界f64运算规约。
    pub phase_radians: f32,
}

impl Default for CanvasWindParameters {
    fn default() -> Self {
        Self {
            enabled: false,
            direction: [1.0, 0.0],
            amplitude: 0.1,
            root_height: 0.0,
            bend_height: 1.0,
            frequency_hz: 1.0,
            phase_radians: 0.0,
        }
    }
}

impl CanvasWindParameters {
    /// 校验所有声明值；实际GPU组合、bounds和资源容量仍由联合冷计划准入。
    pub fn validate(&self) -> Result<(), CanvasWindError> {
        let invalid = |field| CanvasWindError::InvalidParameter { field };
        if self.direction.iter().any(|value| !value.is_finite()) || self.direction == [0.0; 2] {
            return Err(invalid("direction"));
        }
        for (field, value) in [
            ("amplitude", self.amplitude),
            ("root_height", self.root_height),
            ("bend_height", self.bend_height),
            ("frequency_hz", self.frequency_hz),
            ("phase_radians", self.phase_radians),
        ] {
            if !value.is_finite() {
                return Err(invalid(field));
            }
        }
        if self.amplitude < 0.0 {
            return Err(invalid("amplitude"));
        }
        if self.bend_height <= 0.0 {
            return Err(invalid("bend_height"));
        }
        if self.frequency_hz < 0.0 {
            return Err(invalid("frequency_hz"));
        }
        Ok(())
    }
}
