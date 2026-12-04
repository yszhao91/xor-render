//! 获准目录一次移交；Copy和GPU消费者共图执行，不写普通replay日志。
use super::*;
use crate::canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads};
use crate::production::RenderWorkStats;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_hlod_frame(
        &mut self,
        device: &wgpu::Device,
        plan: HlodFramePlan,
    ) {
        let graph_leases = plan.resource_leases();
        match plan.source {
            SourceUpdate::Keep => {}
            SourceUpdate::Clear => self.hlod.sources = None,
            SourceUpdate::Replace(next) => self.hlod.sources = Some(*next),
            SourceUpdate::Delta(delta) => self
                .hlod
                .sources
                .as_mut()
                .expect("同版来源")
                .commit_delta(delta),
        }
        self.pending_resource_updates.hlod = plan.stats;
        self.pending_resource_updates.hlod.cpu_source_metadata_bytes =
            self.hlod.sources.as_ref().map_or(0, |s| s.retained_bytes())
                + self.hlod.world.as_ref().map_or(0, |w| w.bytes());
        self.diagnostics.hlod = self.pending_resource_updates.hlod;
        self.hlod.active = plan.active;
        if !plan.active {
            return;
        }
        self.hlod._graph_leases = graph_leases;
        self.hlod.flat = plan.flat.map(|p| p.create(device));
        self.hlod.lod = plan.lod.map(|p| p.create(device));
        self.hlod.cut_digests = plan.cut_digests;
    }
    pub(in crate::canvas_wgpu::scene) fn encode_hlod_catalogs(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
    ) -> RenderWorkStats {
        let mut work = RenderWorkStats::default();
        if !self.hlod.active {
            return work;
        }
        if let Some(owner) = &self.hlod.flat {
            let (buffer, lease) = self
                .visibility
                .as_ref()
                .and_then(|v| v.scene.as_ref())
                .expect("实际flat来源")
                .hlod_catalog();
            work.buffer_copy_bytes += owner.copy(encoder, uploads, buffer, lease);
            work.buffer_copy_commands += 1;
        }
        if let Some(owner) = &self.hlod.lod {
            let (buffer, lease) = self.lod.as_ref().expect("实际LOD来源").hlod_catalog();
            work.buffer_copy_bytes += owner.copy(encoder, uploads, buffer, lease);
            work.buffer_copy_commands += 1;
        }
        self.pending_resource_updates.hlod.frame_catalog_copy_bytes = work.buffer_copy_bytes;
        work
    }
}
impl HlodState {
    pub(in crate::canvas_wgpu::scene) fn flat(&self) -> Option<&HlodCatalogOwner> {
        self.active.then_some(self.flat.as_deref()).flatten()
    }
    pub(in crate::canvas_wgpu::scene) fn lod(&self) -> Option<&HlodCatalogOwner> {
        self.active.then_some(self.lod.as_deref()).flatten()
    }
}
