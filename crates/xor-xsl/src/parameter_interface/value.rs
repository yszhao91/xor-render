//! 参数值自带类型tag；整数和布尔从不经f32中转，浮点身份保留IEEE原位。
use super::MaterialParameterInterfaceError as Error;
mod bits;
mod codec;
mod literal;

/// 首片只有固定标量与f32向量；不隐式把矩阵、数组或资源当成数值cell。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialParameterType {
    Bool,
    I32,
    U32,
    F32,
    Vec2,
    Vec3,
    Vec4,
}

impl MaterialParameterType {
    /// 同一语言接口的WGSL值类型，供Native导入和Renderer包装共用。
    pub const fn wgsl_type_name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::I32 => "i32",
            Self::U32 => "u32",
            Self::F32 => "f32",
            Self::Vec2 => "vec2<f32>",
            Self::Vec3 => "vec3<f32>",
            Self::Vec4 => "vec4<f32>",
        }
    }
    /// 实际有效字数，其余cell尾字必须严格为零。
    pub const fn components(self) -> usize {
        match self {
            Self::Vec2 => 2,
            Self::Vec3 => 3,
            Self::Vec4 => 4,
            _ => 1,
        }
    }
    pub(super) const fn identity_tag(self) -> u8 {
        match self {
            Self::Bool => 0,
            Self::I32 => 1,
            Self::U32 => 2,
            Self::F32 => 3,
            Self::Vec2 => 4,
            Self::Vec3 => 5,
            Self::Vec4 => 6,
        }
    }
    pub(super) const fn wire_tag(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::I32 => "i32",
            Self::U32 => "u32",
            Self::F32 => "f32",
            Self::Vec2 => "vec2",
            Self::Vec3 => "vec3",
            Self::Vec4 => "vec4",
        }
    }
}

/// Rust调用者可构造该值；进入声明/编码/序列化的所有入口都会验证有限数值。
#[derive(Debug, Clone)]
pub enum MaterialParameterValue {
    Bool(bool),
    I32(i32),
    U32(u32),
    F32(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
}

impl MaterialParameterValue {
    /// 值的tag就是类型权威，声明不重复持有可能冲突的type字段。
    pub const fn value_type(&self) -> MaterialParameterType {
        match self {
            Self::Bool(_) => MaterialParameterType::Bool,
            Self::I32(_) => MaterialParameterType::I32,
            Self::U32(_) => MaterialParameterType::U32,
            Self::F32(_) => MaterialParameterType::F32,
            Self::Vec2(_) => MaterialParameterType::Vec2,
            Self::Vec3(_) => MaterialParameterType::Vec3,
            Self::Vec4(_) => MaterialParameterType::Vec4,
        }
    }
    /// 拒绝NaN/Inf，不钳制、不把非法值伪装为默认零。
    pub fn validate(&self) -> Result<(), Error> {
        let floats: &[f32] = match self {
            Self::F32(value) => std::slice::from_ref(value),
            Self::Vec2(values) => values,
            Self::Vec3(values) => values,
            Self::Vec4(values) => values,
            _ => &[],
        };
        if let Some(component) = floats.iter().position(|value| !value.is_finite()) {
            return Err(Error::NonFinite { component });
        }
        Ok(())
    }
    pub(super) fn canonical_words(&self) -> [u32; 4] {
        match self {
            Self::Bool(value) => [u32::from(*value), 0, 0, 0],
            Self::I32(value) => [*value as u32, 0, 0, 0],
            Self::U32(value) => [*value, 0, 0, 0],
            Self::F32(value) => [value.to_bits(), 0, 0, 0],
            Self::Vec2(value) => [value[0].to_bits(), value[1].to_bits(), 0, 0],
            Self::Vec3(value) => [
                value[0].to_bits(),
                value[1].to_bits(),
                value[2].to_bits(),
                0,
            ],
            Self::Vec4(value) => value.map(f32::to_bits),
        }
    }
}

impl PartialEq for MaterialParameterValue {
    fn eq(&self, other: &Self) -> bool {
        self.value_type() == other.value_type() && self.canonical_words() == other.canonical_words()
    }
}
impl Eq for MaterialParameterValue {}
