//! 作者override选择器和严格标量值；它们不是材质实例参数或GPU数值银行。

/// Name可作为带@id声明的友好别名；二者最终解析到同一个原声明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShaderModuleOverrideSelector {
    Name(String),
    Id(u16),
}

/// 标量保持真实类型；F16Bits是IEEE binary16位输入，不是F32别名或十进制文本。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShaderModuleScalarValue {
    Bool(bool),
    I32(i32),
    U32(u32),
    F32(f32),
    F16Bits(u16),
}

/// 显式typed覆盖；非有限浮点、不同类型和同一声明的重复别名均拒绝。
#[derive(Debug, Clone, PartialEq)]
pub struct ShaderModuleOverrideValue {
    pub selector: ShaderModuleOverrideSelector,
    pub value: ShaderModuleScalarValue,
}
