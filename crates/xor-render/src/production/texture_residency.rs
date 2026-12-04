//! 作者纹理完整链与实际GPU驻留质量分离；默认不降低作者精度。
mod settings;
#[cfg(test)]
mod tests;
use serde::{Deserialize, Serialize};
pub use settings::{MaterialTextureStreamingSettings, MaterialTextureStreamingSettingsError};

/// 同一渲染器全部材质槽共享政策；Auto必须由真实候选上传/完成/替换链消费。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialTextureResidencyPolicy {
    /// 保留作者第零层及全部已有mip。
    #[default]
    Full,
    /// 选择最长边不超过此值与实际Device上限的第一个已有作者mip。
    /// 零或缺少符合要求的作者层必须拒绝，不热生成或静默换成Full。
    MaxDimension(u32),
    /// 显式自动驻留；原完整CPU作者源不变，实际GPU尾按需求与原硬预算异步升降。
    Auto,
}

impl MaterialTextureResidencyPolicy {
    /// 设置自身与GPU资格另行验证；此处绝不把Auto解释为固定MaxDimension。
    pub const fn validate(self) -> Result<(), &'static str> {
        match self {
            Self::MaxDimension(0) => Err("材质纹理最大驻留尺寸必须大于零"),
            _ => Ok(()),
        }
    }
}
