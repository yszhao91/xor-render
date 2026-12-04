//! signed有限高度不量化；保留原FLOAT32及负零位型。
use sha2::{Digest, Sha256};
use std::sync::Arc;
use xor_base::{XorError, XorResult};

/// 与原Cook/decode工作账本合并，不能借默认值覆盖调用者缩限。
#[derive(Debug, Clone, Copy)]
pub struct HeightfieldLimits {
    pub max_source_bytes: u64,
    pub max_cpu_peak_bytes: u64,
    pub retained_source_bytes: u64,
    pub max_dimension: u32,
}
impl Default for HeightfieldLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 256 << 20,
            max_cpu_peak_bytes: 1 << 30,
            retained_source_bytes: 0,
            max_dimension: 4097,
        }
    }
}

/// 一份作者高度源；无第二个逐帧高度集合。
#[derive(Debug, Clone)]
pub struct HeightfieldPayload {
    width: u32,
    height: u32,
    heights: Arc<[f32]>,
    digest: [u8; 32],
}
impl HeightfieldPayload {
    /// 先核实际输入容量和所有值，成功后只借原Arc，不重采样。
    pub fn from_heights(
        width: u32,
        height: u32,
        heights: Arc<[f32]>,
        limits: HeightfieldLimits,
    ) -> XorResult<Self> {
        let bytes = limits.checked_bytes(width, height, 1)?;
        if heights.len() as u64 != bytes / 4 || heights.iter().any(|v| !v.is_finite()) {
            return Err(invalid("高度尺寸或数值无效"));
        }
        let mut hash = Sha256::new();
        hash.update(width.to_le_bytes());
        hash.update(height.to_le_bytes());
        for value in heights.iter() {
            hash.update(value.to_bits().to_le_bytes());
        }
        Ok(Self {
            width,
            height,
            heights,
            digest: hash.finalize().into(),
        })
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }
    /// 借同一规范样本Arc给有界冷适配器，不能建立第二作者高度数组。
    pub fn heights_arc(&self) -> Arc<[f32]> {
        Arc::clone(&self.heights)
    }
    pub fn source_digest(&self) -> [u8; 32] {
        self.digest
    }
    /// 不含其他owner或allocator RSS，仅规范高度Arc的逻辑载荷。
    pub fn logical_bytes(&self) -> u64 {
        self.heights.len() as u64 * 4
    }
    /// 空heightmap的明确flat来源；有界分配一次，非每帧生成。
    pub fn flat(width: u32, height: u32, limits: HeightfieldLimits) -> XorResult<Self> {
        let bytes = limits.checked_bytes(width, height, 2)?;
        let count = usize::try_from(bytes / 4).map_err(|_| invalid("高度容量超过主机地址"))?;
        let mut values = Vec::new();
        values
            .try_reserve_exact(count)
            .map_err(|_| invalid("高度分配失败"))?;
        values.resize(count, 0.0);
        Self::from_heights(width, height, values.into(), limits)
    }
}
impl HeightfieldLimits {
    pub(super) fn checked_bytes(self, width: u32, height: u32, copies: u64) -> XorResult<u64> {
        if width < 3 || height < 3 || width > self.max_dimension || height > self.max_dimension {
            return Err(invalid("高度尺寸超出实际限额"));
        }
        let bytes = u64::from(width)
            .checked_mul(height.into())
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| invalid("高度容量溢出"))?;
        let peak = bytes
            .checked_mul(copies)
            .and_then(|n| n.checked_add(self.retained_source_bytes))
            .ok_or_else(|| invalid("高度准备峰值溢出"))?;
        if bytes > self.max_source_bytes || peak > self.max_cpu_peak_bytes {
            return Err(invalid("高度源或联合工作容量超过额度"));
        }
        Ok(bytes)
    }
}
pub(super) fn invalid(reason: &str) -> XorError {
    XorError::message(reason)
}

impl PartialEq for HeightfieldPayload {
    /// 来源位型身份包含负零；资产结果比较不得把-0与+0折成同一作者内容。
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.digest == other.digest
            && (Arc::ptr_eq(&self.heights, &other.heights)
                || self
                    .heights
                    .iter()
                    .zip(other.heights.iter())
                    .all(|(a, b)| a.to_bits() == b.to_bits()))
    }
}
