//! 外部烘焙输入身份关联；此receipt不能证明程序已完成物理积分。
use super::{error, LightmapPayloadLimits};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Component, Path},
};
use xor_base::XorResult;

/// 同静态作者输入的冷摘要，不包含相机、选择或lightmap绑定自身。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightmapBakeSourceProof {
    pub version: u8,
    pub digest: [u8; 32],
}
impl LightmapBakeSourceProof {
    pub const VERSION: u8 = 1;
    pub fn validate(self) -> XorResult<()> {
        if self.version != Self::VERSION || self.digest == [0; 32] {
            Err(error("lightmap输入receipt版本或摘要无效"))
        } else {
            Ok(())
        }
    }
}
/// 同一atlas的原对象稳定ID及UV1矩形；不是另一个对象/变换权威。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightmapReceiver {
    pub object_id: String,
    pub uv_scale: [f32; 2],
    pub uv_offset: [f32; 2],
}
impl LightmapReceiver {
    pub fn validate(&self) -> XorResult<()> {
        if self.object_id.is_empty() || self.object_id.len() > 2048 {
            return Err(error("lightmap receiver对象ID必须非空且有界"));
        }
        for (&scale, &offset) in self.uv_scale.iter().zip(&self.uv_offset) {
            if !scale.is_finite()
                || !offset.is_finite()
                || scale <= 0.0
                || offset < 0.0
                || f64::from(scale) + f64::from(offset) > 1.0
            {
                return Err(error("lightmap atlas矩形必须有限、正尺度并位于[0,1]"));
            }
        }
        Ok(())
    }
}
/// .lightmap唯一作者格式；固定RGB=间接E/π，无sRGB/BC7/曝光转换选项。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightmapManifest {
    pub version: u8,
    pub hdr_path: String,
    pub source_proof: LightmapBakeSourceProof,
    #[serde(deserialize_with = "receiver_directory")]
    pub receivers: Vec<LightmapReceiver>,
}
impl LightmapManifest {
    pub fn validate(&self, limits: LightmapPayloadLimits) -> XorResult<()> {
        if self.version != 1
            || self.receivers.is_empty()
            || self.receivers.len() > limits.max_receivers.min(4096) as usize
        {
            return Err(error("lightmap manifest版本或receiver目录无效"));
        }
        self.source_proof.validate()?;
        validate_hdr_path(&self.hdr_path)?;
        let mut ids = BTreeSet::new();
        for receiver in &self.receivers {
            receiver.validate()?;
            if !ids.insert(receiver.object_id.as_str()) {
                return Err(error("lightmap receiver对象ID重复"));
            }
        }
        Ok(())
    }
    pub fn receiver(&self, object_id: &str) -> Option<&LightmapReceiver> {
        self.receivers.iter().find(|r| r.object_id == object_id)
    }
    /// 输出期间即限制64KiB；不能先分配整个大目录再发现wire超限。
    pub fn encoded_json(&self, limits: LightmapPayloadLimits) -> XorResult<Vec<u8>> {
        let cap = limits.max_manifest_bytes.min(65536);
        limits.admit(cap, 0, self.dynamic_capacity_bytes()?, 0)?;
        self.validate(limits)?;
        let mut writer = BoundedJson {
            bytes: Vec::new(),
            cap,
        };
        writer
            .bytes
            .try_reserve_exact(cap as usize)
            .map_err(|e| error(e.to_string()))?;
        serde_json::to_writer(&mut writer, self)
            .map_err(|e| error(format!("lightmap有界manifest编码失败: {e}")))?;
        Ok(writer.bytes)
    }
    /// 真实Vec/String逻辑容量；不含分配器、栈或外宿主未知RSS。
    pub fn dynamic_capacity_bytes(&self) -> XorResult<u64> {
        let mut bytes = (self.receivers.capacity() as u64)
            .checked_mul(std::mem::size_of::<LightmapReceiver>() as u64)
            .and_then(|n| n.checked_add(self.hdr_path.capacity() as u64))
            .ok_or_else(|| error("lightmap receiver容量溢出"))?;
        for receiver in &self.receivers {
            bytes = bytes
                .checked_add(receiver.object_id.capacity() as u64)
                .ok_or_else(|| error("lightmap ID容量溢出"))?;
        }
        Ok(bytes)
    }
}
struct BoundedJson {
    bytes: Vec<u8>,
    cap: u64,
}
impl std::io::Write for BoundedJson {
    fn write(&mut self, part: &[u8]) -> std::io::Result<usize> {
        let next = self
            .bytes
            .len()
            .checked_add(part.len())
            .filter(|n| *n as u64 <= self.cap)
            .ok_or_else(|| std::io::Error::other("lightmap manifest超过64KiB"))?;
        self.bytes
            .try_reserve_exact(next - self.bytes.len())
            .map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(part);
        Ok(part.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
pub(super) fn parse_manifest(
    bytes: &[u8],
    limits: LightmapPayloadLimits,
) -> XorResult<LightmapManifest> {
    limits.small_bytes(bytes.len() as u64)?;
    // 先有界wire+JSON小目录工作，再反序列化；不等Vec分配后才限制目录。
    limits.admit(bytes.len() as u64, 0, bytes.len() as u64, 0)?;
    let manifest: LightmapManifest =
        serde_json::from_slice(bytes).map_err(|e| error(format!("lightmap manifest无效: {e}")))?;
    manifest.validate(limits)?;
    Ok(manifest)
}
fn validate_hdr_path(path: &str) -> XorResult<()> {
    let parsed = Path::new(path);
    if path.is_empty()
        || path.len() > 2048
        || path.contains(['\\', ':'])
        || !parsed
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
        || !parsed
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("hdr"))
    {
        Err(error("lightmap HDR必须是manifest旁的规范相对.hdr路径"))
    } else {
        Ok(())
    }
}
fn receiver_directory<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<Vec<LightmapReceiver>, D::Error> {
    struct Directory;
    impl<'de> serde::de::Visitor<'de> for Directory {
        type Value = Vec<LightmapReceiver>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("最多4096个lightmap receiver")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut entries = Vec::new();
            while let Some(entry) = seq.next_element::<LightmapReceiver>()? {
                if entries.len() == 4096 {
                    return Err(serde::de::Error::custom("lightmap receiver超过4096"));
                }
                entries.push(entry);
            }
            Ok(entries)
        }
    }
    decoder.deserialize_seq(Directory)
}
