//! 原Scene内的静态代理森林；作者/资产仍唯一权威，所有目录是同帧派生数据。
mod cut;
pub(in crate::canvas_wgpu::scene) mod error;
mod execution;
pub(in crate::canvas_wgpu::scene) mod membership;
pub(in crate::canvas_wgpu::scene) mod owner;
mod planning;
mod sources;
#[cfg(test)]
mod test_observation;
#[cfg(test)]
mod tests;
pub(in crate::canvas_wgpu) mod world;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use owner::{CatalogPlan, HlodCatalogOwner};
use sources::{HlodSources, SourceUpdate};
use std::sync::Arc;
#[derive(Default)]
pub(super) struct HlodState {
    sources: Option<HlodSources>,
    flat: Option<Arc<HlodCatalogOwner>>,
    lod: Option<Arc<HlodCatalogOwner>>,
    active: bool,
    pub(super) cut_digests: [[u8; 32]; 16],
    world: Option<world::HlodWorldSourcePlan>,
    _graph_leases: Vec<ResourceLease>,
}
pub(in crate::canvas_wgpu) struct HlodFrameInputs<'a> {
    pub scene: &'a crate::canvas_scene::CanvasSceneSnapshot,
    pub assets: &'a crate::production::RenderAssetSnapshot,
    /// 新资产计划的同次已编译库；None借当前库，不重复编译。
    pub materials: Option<&'a crate::production::CompiledMaterialLibrary>,
    pub views: &'a crate::canvas_wgpu::views::FrameViewsPlan,
    pub assets_changed: bool,
    pub refresh_sources: bool,
    pub changed_objects: &'a std::collections::HashSet<usize>,
}
pub(in crate::canvas_wgpu) struct HlodFramePlan {
    source: SourceUpdate,
    flat: Option<CatalogPlan>,
    lod: Option<CatalogPlan>,
    active: bool,
    cut_digests: [[u8; 32]; 16],
    graph: Arc<crate::production::HlodGraphLayout>,
    stats: crate::production::hlod::HlodFrameDiagnostics,
}
impl HlodFramePlan {
    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> &Arc<crate::production::HlodGraphLayout> {
        &self.graph
    }
    pub(in crate::canvas_wgpu) fn resource_leases(&self) -> Vec<ResourceLease> {
        self.flat
            .iter()
            .chain(self.lod.iter())
            .flat_map(|p| p.leases().map(Clone::clone))
            .collect()
    }
    pub(in crate::canvas_wgpu) fn cut_digest(&self, slot: u32) -> [u8; 32] {
        self.cut_digests[slot as usize]
    }
}
