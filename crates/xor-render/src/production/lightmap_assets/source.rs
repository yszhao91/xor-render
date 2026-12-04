//! 一个source owner只prepare一次；冷mapper按同key/revision/像素Arc复用整个准备。
use super::LightmapAssetError as Error;
use half::f16;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use xor_asset::{LightmapManifest, LightmapPayload, LightmapPayloadLimits};

struct Prepared {
    payload: LightmapPayload,
    rgba16f_le: Arc<[u8]>,
    content_id: [u8; 32],
}
/// 真实线性E/π；只读切片不外曝完整prepared/payload克隆，保来源身份与原值。
#[derive(Clone)]
pub struct RenderLightmapAsset {
    key: Arc<str>,
    revision: u64,
    source: Arc<Prepared>,
}
impl std::fmt::Debug for RenderLightmapAsset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderLightmapAsset")
            .field("key", &self.key)
            .field("revision", &self.revision)
            .field("width", &self.width())
            .field("height", &self.height())
            .finish_non_exhaustive()
    }
}
impl PartialEq for RenderLightmapAsset {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.revision == other.revision
            && Arc::ptr_eq(&self.source, &other.source)
    }
}
impl RenderLightmapAsset {
    /// 原1GiB联合冷门；retained只由调用者真实持有域填，不是全进程RSS。
    pub fn from_payload(
        key: impl AsRef<str>,
        revision: u64,
        payload: LightmapPayload,
        limits: LightmapPayloadLimits,
    ) -> Result<Self, Error> {
        let key = key.as_ref();
        if key.len() > 2048 || key.trim().is_empty() || revision == 0 {
            return Err(Error("lightmap资产key/revision无效".into()));
        }
        let pixel_bytes = limits
            .pixel_bytes(payload.width(), payload.height())
            .map_err(|e| Error(e.to_string()))?;
        let small = payload
            .logical_source_bytes()
            .map_err(|e| Error(e.to_string()))?
            .checked_sub(pixel_bytes)
            .ok_or_else(|| Error("lightmap源容量失配".into()))?;
        // Vec→Arc阶段原16WH+half8WH+half副本8WH；不是仅长期24WH。
        let peak = pixel_bytes
            .checked_mul(2)
            .and_then(|n| n.checked_add(small))
            .and_then(|n| n.checked_add(limits.retained_source_bytes))
            .and_then(|n| n.checked_add(limits.max_manifest_bytes.min(65536)))
            .and_then(|n| n.checked_add(key.len() as u64))
            .ok_or_else(|| Error("lightmap准备CPU峰值溢出".into()))?;
        if peak > limits.max_cpu_peak_bytes.min(1 << 30) {
            return Err(Error("lightmap准备超出原联合CPU任务额度".into()));
        }
        let half_bytes =
            usize::try_from(pixel_bytes / 2).map_err(|_| Error("lightmaphalf容量溢出".into()))?;
        let mut half = Vec::new();
        half.try_reserve_exact(half_bytes)
            .map_err(|e| Error(e.to_string()))?;
        let mut digest = Sha256::new();
        digest.update(b"XOR-LIGHTMAP-E-OVER-PI-PREPARED/1\0");
        digest.update(payload.width().to_le_bytes());
        digest.update(payload.height().to_le_bytes());
        let manifest = payload
            .manifest()
            .encoded_json(limits)
            .map_err(|e| Error(e.to_string()))?;
        digest.update(&manifest);
        for pixel in payload.rgba32f() {
            for value in pixel {
                digest.update(value.to_le_bytes());
                // 源已严格finite≤65504，转换不截断/不乘1:64/不应用RGBE曝光。
                half.extend_from_slice(&f16::from_f32(*value).to_bits().to_le_bytes());
            }
        }
        Ok(Self {
            key: key.into(),
            revision,
            source: Arc::new(Prepared {
                payload,
                rgba16f_le: half.into(),
                content_id: digest.finalize().into(),
            }),
        })
    }
    /// 同Ready来源的稳定键，不触发文件IO。
    pub fn key(&self) -> &str {
        &self.key
    }
    /// 原Cook发布修订，不以帧号代替。
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// 原二维源宽度，单位为像素。
    pub fn width(&self) -> u32 {
        self.source.payload.width()
    }
    /// 原二维源高度，单位为像素。
    pub fn height(&self) -> u32 {
        self.source.payload.height()
    }
    /// 原像素及manifest的冷摘要，不在热帧重算。
    pub fn content_id(&self) -> [u8; 32] {
        self.source.content_id
    }
    /// 只读原线性E/π，不应用曝光或输出存储缩放。
    pub fn rgba32f(&self) -> &[[f32; 4]] {
        self.source.payload.rgba32f()
    }
    /// 已准备一次的原值half银行；GPU直接上传，不再次乘1/64。
    pub fn rgba16f_le(&self) -> &[u8] {
        &self.source.rgba16f_le
    }
    /// 同像素发布的实际atlas和外部烘焙来源关联。
    pub fn manifest(&self) -> &LightmapManifest {
        self.source.payload.manifest()
    }
    /// 原HDR元数据只读借用，用于真实owner去重；不开放Payload clone逃逸。
    pub fn metadata(&self) -> &xor_asset::EnvironmentMetadata {
        self.source.payload.metadata()
    }
    /// 同prepared的结构身份/字节；不含像素、manifest与metadata Arc载荷，供冷域精确去重。
    pub fn retained_source_overhead(&self) -> (usize, u64) {
        (
            Arc::as_ptr(&self.source) as usize,
            std::mem::size_of::<Prepared>() as u64,
        )
    }
    /// 当前可证明owned源+half逻辑容量；不外推RSS，不按key计算假复用。
    pub fn logical_source_bytes(&self) -> Result<u64, Error> {
        self.source
            .payload
            .logical_source_bytes()
            .map_err(|e| Error(e.to_string()))?
            .checked_add(self.source.rgba16f_le.len() as u64)
            .ok_or_else(|| Error("lightmap准备源容量溢出".into()))
    }
    /// 冷银行alias只更改身份，共享已准备的32F/half/manifest；不第二次分配。
    pub(in crate::production) fn with_identity(
        &self,
        key: String,
        revision: u64,
    ) -> Result<Self, Error> {
        if key.trim().is_empty() || key.len() > 2048 || revision == 0 {
            return Err(Error("lightmap身份无效".into()));
        }
        Ok(Self {
            key: key.into(),
            revision,
            source: Arc::clone(&self.source),
        })
    }
    pub(in crate::production) fn payload(&self) -> &LightmapPayload {
        &self.source.payload
    }
    pub(crate) fn source_owner_identity(&self) -> usize {
        Arc::as_ptr(&self.source) as usize
    }
}
