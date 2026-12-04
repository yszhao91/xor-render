//! 不可变可信HDR lightmap；像素、语义与manifest同一发布，不承载GPU后端。
use super::{error, LightmapManifest, LightmapPayloadLimits};
use crate::EnvironmentMetadata;
use std::sync::Arc;
use xor_base::XorResult;

/// 原值线性Rec709间接E/π；half/1:64输出存储转换属于下游各自一次操作。
#[derive(Debug, Clone, PartialEq)]
pub struct LightmapPayload {
    width: u32,
    height: u32,
    rgba32f: Arc<[[f32; 4]]>,
    manifest: Arc<LightmapManifest>,
    metadata: Arc<EnvironmentMetadata>,
}
impl LightmapPayload {
    /// safe构造先完整验证；无可变字段/unchecked serde/隐藏颜色配方。
    pub fn from_rgba32f(
        width: u32,
        height: u32,
        rgba32f: Arc<[[f32; 4]]>,
        manifest: LightmapManifest,
        metadata: EnvironmentMetadata,
        limits: LightmapPayloadLimits,
    ) -> XorResult<Self> {
        let pixels = limits.pixel_bytes(width, height)?;
        let small = manifest
            .dynamic_capacity_bytes()?
            .checked_add(
                metadata
                    .dynamic_capacity_bytes()
                    .map_err(|e| error(e.to_string()))?,
            )
            .ok_or_else(|| error("lightmap元数据容量溢出"))?;
        limits.admit(0, pixels, small, 1)?;
        manifest.validate(limits)?;
        metadata.validate().map_err(|e| error(e.to_string()))?;
        if rgba32f.len() as u64 != pixels / 16 {
            return Err(error("lightmap像素数量与尺寸不一致"));
        }
        for pixel in rgba32f.iter() {
            validate_pixel(*pixel)?;
        }
        Ok(Self {
            width,
            height,
            rgba32f,
            manifest: Arc::new(manifest),
            metadata: Arc::new(metadata),
        })
    }
    /// 原二维源宽度，单位为像素。
    pub fn width(&self) -> u32 {
        self.width
    }
    /// 原二维源高度，单位为像素。
    pub fn height(&self) -> u32 {
        self.height
    }
    /// 只读原线性E/π，不应用曝光或输出存储缩放。
    pub fn rgba32f(&self) -> &[[f32; 4]] {
        &self.rgba32f
    }
    /// 资产层共享不可变像素；下游受管prepared只开放只读切片。
    pub fn rgba32f_arc(&self) -> Arc<[[f32; 4]]> {
        Arc::clone(&self.rgba32f)
    }
    /// 同像素发布的实际atlas和外部烘焙来源关联。
    pub fn manifest(&self) -> &LightmapManifest {
        &self.manifest
    }
    /// 原RGBE头记录，不再次应用EXPOSURE、不声称绝对光度单位。
    pub fn metadata(&self) -> &EnvironmentMetadata {
        &self.metadata
    }
    /// 实际owned像素与目录逻辑容量，不外推进程RSS。
    pub fn logical_source_bytes(&self) -> XorResult<u64> {
        self.manifest
            .dynamic_capacity_bytes()?
            .checked_add(
                self.metadata
                    .dynamic_capacity_bytes()
                    .map_err(|e| error(e.to_string()))?,
            )
            .and_then(|n| n.checked_add((self.rgba32f.len() as u64).checked_mul(16)?))
            .ok_or_else(|| error("lightmap实际source容量溢出"))
    }
}
pub(super) fn validate_pixel(pixel: [f32; 4]) -> XorResult<()> {
    if pixel
        .iter()
        .any(|v| !v.is_finite() || *v < 0.0 || *v > 65504.0)
        || pixel[3] != 1.0
    {
        Err(error("lightmap必须是非负有限HDR RGB≤65504且alpha1"))
    } else {
        Ok(())
    }
}
