//! 固定cell的严格编解码；布局无隐式转换或未初始化尾字。
use super::{Error, MaterialParameterType as Type, MaterialParameterValue as Value};

impl Value {
    /// 输出一个完整16-byte cell，先验证所有浮点分量，尾字固定为0。
    pub fn to_cell(&self) -> Result<[u32; 4], Error> {
        self.validate()?;
        Ok(self.canonical_words())
    }
    /// 按外部已验证声明类型解码；bool只认0/1，所有未使用的尾字必须为0。
    pub fn from_cell(value_type: Type, words: [u32; 4]) -> Result<Self, Error> {
        if let Some(tail) = words[value_type.components()..]
            .iter()
            .position(|word| *word != 0)
        {
            return Err(Error::NonZeroPadding {
                word: value_type.components() + tail,
            });
        }
        let value = match value_type {
            Type::Bool => match words[0] {
                0 => Self::Bool(false),
                1 => Self::Bool(true),
                word => return Err(Error::InvalidBoolWord(word)),
            },
            Type::I32 => Self::I32(words[0] as i32),
            Type::U32 => Self::U32(words[0]),
            Type::F32 => Self::F32(f32::from_bits(words[0])),
            Type::Vec2 => Self::Vec2([f32::from_bits(words[0]), f32::from_bits(words[1])]),
            Type::Vec3 => Self::Vec3([
                f32::from_bits(words[0]),
                f32::from_bits(words[1]),
                f32::from_bits(words[2]),
            ]),
            Type::Vec4 => Self::Vec4(words.map(f32::from_bits)),
        };
        value.validate()?;
        Ok(value)
    }
}
