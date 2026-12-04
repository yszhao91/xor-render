//! 资产纹理的纯计划与准入后提交；上传日志和材质读取共享实际分配身份。
mod access;
#[cfg(test)]
mod budget_tests;
mod commit;
#[cfg(test)]
mod encoding_tests;
pub(super) mod graph;
#[cfg(test)]
mod mip_provenance_tests;
pub(super) mod physical;
#[cfg(test)]
mod physical_tests;
mod plan;
#[cfg(test)]
mod residency_tests;
mod resolve;
pub(in crate::canvas_wgpu::scene::textures) mod source;
mod stats;
#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod tests;

use super::{plan::MipUploadPlan, resident::ResidentTextureLayout, TextureResidencyDescriptor};
use crate::canvas_wgpu::resource_budget::ResourceReservation;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// 全取消恢复不能信任编码时写入的asset修订；不可变fallback bank仍可复用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum TexturePlanMode {
    Normal,
    AuthoritativeRebuild,
}

pub(in crate::canvas_wgpu::scene::textures) enum TextureAction {
    Upload {
        index: usize,
        mips: Vec<MipUploadPlan>,
        layout: ResidentTextureLayout,
        revision: Revision,
        physical: physical::ColdPhysicalIdentity,
    },
    /// 保留逻辑修订；实际分配和上传根由同次冷计划冻结。
    Alias {
        key: String,
        revision: Revision,
        source: physical::PhysicalSource,
    },
    Remove(String),
    /// 已完成的候选同票据发布；不重复上传或预留。
    Promote {
        key: String,
        owner: Arc<super::streaming::CandidateOwner>,
    },
}

/// 未消费预留也计入账本；后续任一准入失败时Drop自动退款。
pub(in crate::canvas_wgpu) struct TextureUpdatePlan {
    pub(in crate::canvas_wgpu::scene::textures) actions: Vec<TextureAction>,
    pub(in crate::canvas_wgpu::scene::textures) streaming_sources:
        Option<super::streaming::SourceDirectory>,
    pub(in crate::canvas_wgpu::scene::textures) normal_moments: super::normal_moments::MomentPlan,
    pub(in crate::canvas_wgpu::scene::textures) live: HashSet<String>,
    pub(in crate::canvas_wgpu::scene::textures) rejected: u32,
    pub(in crate::canvas_wgpu::scene::textures) fallback_needed: bool,
    pub(in crate::canvas_wgpu::scene::textures) reservation: ResourceReservation,
    pub(in crate::canvas_wgpu::scene::textures) expected_resource_count: u32,
    pub(in crate::canvas_wgpu::scene::textures) expected_mip_levels: u32,
    pub(in crate::canvas_wgpu::scene::textures) sampling_metadata:
        HashMap<String, super::TextureSamplingMetadata>,
    pub(in crate::canvas_wgpu::scene::textures) mip_provenances:
        HashMap<String, xor_asset::TextureMipProvenance>,
    pub(in crate::canvas_wgpu::scene::textures) residency_directory:
        Arc<[TextureResidencyDescriptor]>,
    pub(in crate::canvas_wgpu::scene::textures) encoding_decisions:
        Arc<[crate::production::TextureEncodingDecision]>,
    /// 保守暂存含对齐/块碎片；与常驻mip逻辑容量分别准入。
    pub(in crate::canvas_wgpu) staging_bytes: u64,
    pub(in crate::canvas_wgpu::scene::textures) physical_graph: graph::TexturePhysicalGraphPlan,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Revision {
    pub(super) value: u64,
    pub(super) srgb: bool,
    pub(super) mip_provenance: Option<xor_asset::TextureMipProvenance>,
    pub(super) format: wgpu::TextureFormat,
    pub(super) derived_payload_digest: Option<[u8; 32]>,
    pub(super) extent: [u32; 2],
    pub(super) mip_count: usize,
    pub(super) source_extent: [u32; 2],
    pub(super) source_mip_count: usize,
    pub(super) first_source_mip: u32,
    pub(super) sampling_scale: [f32; 2],
}

/// 冷计划基线；恢复方式与是否需要bank是同一次实际缓存解析的结果。
struct TexturePlanBase {
    mode: TexturePlanMode,
    fallback_needed: bool,
}

impl Revision {
    /// 作者mip域与实际View首层同版，禁止从NPOT尾尺寸反推来源。
    pub(super) fn sampling_metadata(self) -> super::TextureSamplingMetadata {
        super::TextureSamplingMetadata {
            scale: self.sampling_scale,
            source_mips: self.source_mips(),
        }
    }
    pub(super) fn source_mips(self) -> [u32; 4] {
        [
            self.source_extent[0],
            self.source_extent[1],
            self.source_mip_count as u32,
            self.first_source_mip,
        ]
    }
}
