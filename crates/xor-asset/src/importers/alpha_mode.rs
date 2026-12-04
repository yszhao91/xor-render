//! 后端无关的覆盖语义，与glTF及材质载荷共用；Blend不等同剪裁。
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum MaterialAlphaMode {
    /// 忽略源alpha，写不透明颜色和深度。
    #[default]
    Opaque,
    /// 保留alpha>=cutoff的片元，并写不透明颜色和深度。
    Mask,
    /// over混合语义；运行时必须另行实现排序/深度合同。
    Blend,
}

/// glTF与Xor材质默认剪裁阈值；Opaque时不消费此值。
pub const fn default_alpha_cutoff() -> f32 {
    0.5
}
