use crate::production::{RenderAssetSnapshot, RuntimeRenderOptions};
use std::sync::Arc;

/// 冷解析各独立限额；零与低额度原样使用，不是RSS或GPU预算。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderAssetPackageLimits {
    pub max_metadata_bytes: u64,
    pub max_payload_bytes: u64,
    pub max_decoded_payload_bytes: u64,
    pub max_asset_records: u32,
    pub max_blob_records: u32,
    pub max_submesh_records: u32,
    pub max_mip_references: u32,
    pub max_lod_level_references: u32,
    pub max_lod_levels_per_chain: u32,
    pub max_string_bytes: u32,
    pub max_total_string_bytes: u64,
    pub max_material_parent_depth: u32,
    pub max_resolved_texture_name_bytes: u64,
}

impl Default for RenderAssetPackageLimits {
    fn default() -> Self {
        Self {
            max_metadata_bytes: 16 * 1024 * 1024,
            max_payload_bytes: 1024 * 1024 * 1024,
            max_decoded_payload_bytes: 1024 * 1024 * 1024,
            max_asset_records: 65_536,
            max_blob_records: 262_144,
            max_submesh_records: 262_144,
            max_mip_references: 262_144,
            max_lod_level_references: 262_144,
            max_lod_levels_per_chain: 32,
            max_string_bytes: 4096,
            max_total_string_bytes: 8 * 1024 * 1024,
            max_material_parent_depth: 64,
            max_resolved_texture_name_bytes: 64 * 1024 * 1024,
        }
    }
}

/// 实际包与独占typed载荷统计；名称预估不等同进程峰值内存。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderAssetPackageStats {
    pub texture_count: u32,
    /// 独立环境目录引用数，不是GPU环境ready数。
    pub environment_count: u32,
    /// 唯一实际prepared来源owner数，alias只计一次。
    pub environment_bank_count: u32,
    /// 实际外部lightmap目录数；不代表烘焙或GPUReady数。
    pub lightmap_count: u32,
    /// 独立prepared来源owner数，alias只计一次。
    pub lightmap_bank_count: u32,
    /// 同动态图/八影响银行的真实共享owner数，alias只计一次。
    pub animation_bank_count: u32,
    /// 控制源目录与独立实际payload银行，不代表设备Ready。
    pub terrain_control_count: u32,
    pub terrain_control_bank_count: u32,
    pub terrain_count: u32,
    pub heightfield_bank_count: u32,
    pub mesh_count: u32,
    pub lod_chain_count: u32,
    pub material_count: u32,
    pub material_instance_count: u32,
    pub vertex_bank_count: u32,
    pub index_bank_count: u32,
    pub byte_bank_count: u32,
    pub metadata_bytes: u64,
    pub payload_bytes: u64,
    pub decoded_unique_payload_bytes: u64,
    pub raw_texture_name_bytes: u64,
    pub resolved_texture_name_bytes: u64,
}

/// 完整纯编码结果；调用者负责安全路径及文件发布。
#[derive(Debug)]
pub struct EncodedRenderAssetPackage {
    pub(super) metadata: Vec<u8>,
    pub(super) payload: Vec<u8>,
    pub(super) metadata_hash: [u8; 32],
    pub(super) payload_hash: [u8; 32],
    pub(super) stats: RenderAssetPackageStats,
}

impl EncodedRenderAssetPackage {
    /// 小型目录文件的完整字节，尚未进行外部文件发布。
    pub fn metadata(&self) -> &[u8] {
        &self.metadata
    }
    /// 连续的作者载荷字节，不包含GPU上传行padding。
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }
    /// 外清单可引用的实际metadata文件摘要。
    pub fn metadata_sha256(&self) -> [u8; 32] {
        self.metadata_hash
    }
    /// 外清单可引用的实际payload文件摘要。
    pub fn payload_sha256(&self) -> [u8; 32] {
        self.payload_hash
    }
    /// 已编码结果派生的冷统计，不是CPU峰值或VRAM。
    pub fn stats(&self) -> RenderAssetPackageStats {
        self.stats
    }
}

/// 成功后一次发布的CPU权威快照；surface恢复可继续共享相同几何Arc。
#[derive(Debug, Clone)]
pub struct LoadedRenderAssets {
    /// 冷目录实际读取版本，供联合Scene语义门禁使用，不能由请求配置猜测。
    pub package_version: u32,
    pub assets: Arc<RenderAssetSnapshot>,
    pub options: RuntimeRenderOptions,
    pub stats: RenderAssetPackageStats,
}
