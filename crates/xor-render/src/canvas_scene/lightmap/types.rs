//! atlas关联来自同一次外部manifest，None才是旧无费用语义。
use xor_asset::{LightmapBakeSourceProof, LightmapManifest, LightmapPayloadLimits};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasLightmapError(pub String);
impl std::fmt::Display for CanvasLightmapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for CanvasLightmapError {}
/// 只保存真实源及本receiver affine；相机/选择/lightmap本字段不参加bake source摘要。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasLightmapBinding {
    /// 同Ready载荷的稳定资产键；不保存直接文件IO入口。
    pub asset_key: String,
    /// 实际manifest声明的atlas缩放，不由UI重新猜测。
    pub uv_scale: [f32; 2],
    /// 实际manifest声明的atlas偏移。
    pub uv_offset: [f32; 2],
    /// 外部烘焙关联的静态作者来源身份，不代表积分质量。
    pub source_proof: LightmapBakeSourceProof,
}
impl CanvasLightmapBinding {
    /// 已Ready manifest同object_id严格匹配；用户不录hash或改rect来刷新旧bake。
    pub fn from_manifest(
        key: impl Into<String>,
        manifest: &LightmapManifest,
        object_id: &str,
    ) -> Result<Self, CanvasLightmapError> {
        manifest
            .validate(LightmapPayloadLimits::default())
            .map_err(|e| CanvasLightmapError(e.to_string()))?;
        let receiver = manifest
            .receiver(object_id)
            .ok_or_else(|| CanvasLightmapError("lightmap没有当前对象的receiver".into()))?;
        let binding = Self {
            asset_key: key.into(),
            uv_scale: receiver.uv_scale,
            uv_offset: receiver.uv_offset,
            source_proof: manifest.source_proof,
        };
        binding.validate()?;
        Ok(binding)
    }
    /// 有界检查声明；只有冷来源与实际mesh资格一致才能成为Ready。
    pub fn validate(&self) -> Result<(), CanvasLightmapError> {
        if self.asset_key.len() > 2048 || self.asset_key.trim().is_empty() {
            return Err(CanvasLightmapError("lightmap资产key为空或超限".into()));
        }
        self.source_proof
            .validate()
            .map_err(|e| CanvasLightmapError(e.to_string()))?;
        xor_asset::LightmapReceiver {
            object_id: self.asset_key.clone(),
            uv_scale: self.uv_scale,
            uv_offset: self.uv_offset,
        }
        .validate()
        .map_err(|e| CanvasLightmapError(e.to_string()))
    }
}
/// 资格是实际来源/几何结果，不能仅作者enabled就显示Ready。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasLightmapState {
    Unassigned,
    Ready,
    Stale,
    Unsupported,
    Failed,
}
