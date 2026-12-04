//! 自动驻留的软目标与每帧上传额度；不取代原实际GPU硬账本。
use super::MaterialTextureResidencyPolicy;
use serde::{Deserialize, Serialize};

/// Auto显式启用后才检查跨预算关系，旧Full/固定Mip仍保留原低预算资格。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialTextureStreamingSettings {
    /// 当前作者纹理/统计plane的软目标，不含旧读者、候选与默认bank。
    pub soft_budget_bytes: u64,
    /// 实际对齐后的TextureCopy暂存总量上限；不能按原始像素字节计数。
    pub max_upload_bytes_per_frame: u64,
    /// 期望保留的纹素/屏幕像素比；用于需求估算，不是Shader mip bias。
    pub texels_per_pixel: f32,
    /// 连续有更低需求达到此帧数后降级；升级仍受单候选与上传额度约束。
    pub downshift_delay_frames: u32,
}

impl Default for MaterialTextureStreamingSettings {
    fn default() -> Self {
        Self {
            soft_budget_bytes: 64 * 1024 * 1024,
            max_upload_bytes_per_frame: 8 * 1024 * 1024,
            texels_per_pixel: 1.0,
            downshift_delay_frames: 8,
        }
    }
}

/// 字段与原因均为静态文本；拒绝非法输入，不悄悄夹值或提高原硬额度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaterialTextureStreamingSettingsError {
    pub field: &'static str,
    pub reason: &'static str,
}
impl std::fmt::Display for MaterialTextureStreamingSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}：{}", self.field, self.reason)
    }
}
impl std::error::Error for MaterialTextureStreamingSettingsError {}

impl MaterialTextureStreamingSettings {
    fn invalid(field: &'static str, reason: &'static str) -> MaterialTextureStreamingSettingsError {
        MaterialTextureStreamingSettingsError { field, reason }
    }

    /// 所有模式都检查设置本身；dormant值也不得吞NaN、零或越界输入。
    pub fn validate(self) -> Result<(), MaterialTextureStreamingSettingsError> {
        if self.soft_budget_bytes == 0 {
            return Err(Self::invalid("soft_budget_bytes", "软驻留目标必须大于零"));
        }
        if self.max_upload_bytes_per_frame == 0 {
            return Err(Self::invalid(
                "max_upload_bytes_per_frame",
                "每帧上传额度必须大于零",
            ));
        }
        if !self.texels_per_pixel.is_finite() || !(0.125..=16.0).contains(&self.texels_per_pixel) {
            return Err(Self::invalid(
                "texels_per_pixel",
                "纹素/像素比必须有限且位于[0.125,16]",
            ));
        }
        if !(1..=120).contains(&self.downshift_delay_frames) {
            return Err(Self::invalid(
                "downshift_delay_frames",
                "降级等待帧数必须位于[1,120]",
            ));
        }
        Ok(())
    }

    /// 原硬上限由宿主传入；仅Auto启用时检查关系，不改变Full/固定Mip的准入。
    pub fn validate_for_policy(
        self,
        policy: MaterialTextureResidencyPolicy,
        resident_hard_bytes: u64,
        upload_hard_bytes: u64,
    ) -> Result<(), MaterialTextureStreamingSettingsError> {
        self.validate()?;
        policy
            .validate()
            .map_err(|reason| Self::invalid("material_texture_residency", reason))?;
        if policy != MaterialTextureResidencyPolicy::Auto {
            return Ok(());
        }
        if self.soft_budget_bytes > resident_hard_bytes {
            return Err(Self::invalid(
                "soft_budget_bytes",
                "Auto软目标超过原纹理驻留硬额度",
            ));
        }
        if self.max_upload_bytes_per_frame > upload_hard_bytes {
            return Err(Self::invalid(
                "max_upload_bytes_per_frame",
                "Auto上传额度超过原每帧上传硬额度",
            ));
        }
        Ok(())
    }

    /// GUI/CLI作者数字必须先在f64域检查，再缩窄；顺序与四个公开字段一致。
    pub fn from_f64(values: [f64; 4]) -> Result<Self, MaterialTextureStreamingSettingsError> {
        let whole_u64 = |value: f64, field| {
            if !value.is_finite()
                || value <= 0.0
                || value.fract() != 0.0
                || value >= u64::MAX as f64
            {
                Err(Self::invalid(field, "字节数必须为正整数且可由u64精确表示"))
            } else {
                Ok(value as u64)
            }
        };
        if !values[2].is_finite() || !(0.125..=16.0).contains(&values[2]) {
            return Err(Self::invalid(
                "texels_per_pixel",
                "作者纹素/像素比超出合法有限域",
            ));
        }
        if !values[3].is_finite() || !(1.0..=120.0).contains(&values[3]) || values[3].fract() != 0.0
        {
            return Err(Self::invalid(
                "downshift_delay_frames",
                "作者降级等待必须是[1,120]整数",
            ));
        }
        let result = Self {
            soft_budget_bytes: whole_u64(values[0], "soft_budget_bytes")?,
            max_upload_bytes_per_frame: whole_u64(values[1], "max_upload_bytes_per_frame")?,
            texels_per_pixel: values[2] as f32,
            downshift_delay_frames: values[3] as u32,
        };
        result.validate()?;
        Ok(result)
    }
}
