//! 原纹理缓存的有界异步尾候选；来源、实际GPU owner和完成事实分开。
mod admission;
pub(super) mod auto_plan;
mod commit;
mod demand;
mod directory;
pub(in crate::canvas_wgpu::scene) mod planning;
mod rows;
mod selection;
mod status;
#[cfg(test)]
mod tests;

use super::{GpuTexture, cache::Revision, resident::ResidentTextureLayout};
use crate::{
    canvas_wgpu::{resource_budget::ResourceLease, uploads::ReplayableCopyReceipt},
    production::{RenderTextureAsset, TextureEncodingDecision},
};
use std::{collections::HashMap, sync::Arc};

use demand::TextureStreamingGeometry;
pub(super) use directory::SourceDirectory;
pub(in crate::canvas_wgpu) use planning::TextureStreamingPlan;
pub(in crate::canvas_wgpu) use status::TextureStreamingStats;

#[derive(Clone)]
pub(super) struct Tail {
    pub revision: Revision,
    pub layout: ResidentTextureLayout,
    pub decision: TextureEncodingDecision,
    pub total_bytes: u64,
}
pub(super) struct Source {
    pub asset: Arc<RenderTextureAsset>,
    pub moments: Option<Arc<xor_asset::NormalMomentChain>>,
    pub flags: u32,
    pub tails: Vec<Tail>,
}
pub(super) struct CandidateOwner {
    pub texture: GpuTexture,
    pub moments: Option<super::normal_moments::MomentPair>,
    pub source: Arc<Source>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Cursor {
    pub plane: usize,
    pub mip: usize,
    pub row: u32,
}
pub(super) struct InFlight {
    pub receipt: ReplayableCopyReceipt,
    pub next: Cursor,
}
pub(super) struct Candidate {
    pub owner: Arc<CandidateOwner>,
    pub cursor: Cursor,
    pub flight: Option<InFlight>,
}
impl Candidate {
    // 只有真实完成可推进；最后未提交日志退役时原cursor不变，允许重录同片。
    fn observed_cursor(&self) -> Option<Cursor> {
        match &self.flight {
            Some(flight) if flight.receipt.is_completed() => Some(flight.next),
            Some(flight) if !flight.receipt.is_cancelled_or_idle() => None,
            _ => Some(self.cursor),
        }
    }
    fn ready(&self) -> bool {
        self.observed_cursor()
            .is_some_and(|c| c.plane == self.plane_count())
    }
    fn plane_count(&self) -> usize {
        1 + 2 * usize::from(self.owner.moments.is_some())
    }
}
#[derive(Default)]
pub(super) struct StreamingState {
    pub sources: SourceDirectory,
    pub active_sources: HashMap<String, Arc<Source>>,
    pub candidates: HashMap<String, Candidate>,
    pub stability: HashMap<String, (u32, u32)>,
    pub geometry: Option<Arc<TextureStreamingGeometry>>,
    pub stats: TextureStreamingStats,
}

/// 图的复制目标只持同一次真实预留/分配凭证，不造裸id生命周期。
#[derive(Clone)]
pub(in crate::canvas_wgpu) struct TextureStreamingGraphWrite {
    pub(in crate::canvas_wgpu) lease: ResourceLease,
    pub(in crate::canvas_wgpu) extent: [u32; 2],
    pub(in crate::canvas_wgpu) mip_count: u32,
    pub(in crate::canvas_wgpu) format: wgpu::TextureFormat,
}
