//! 合同只借真正资源/票据；强观察者明确延长实际GPU分配寿命。
use super::{
    history::SkinHistoryCandidate,
    owners::{OwnedBuffer, SkinResources},
};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::SceneRenderer};
use std::sync::Arc;
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct SkinTestSnapshot {
    resources: Arc<SkinResources>,
    previous: Arc<[Option<OwnedBuffer>]>,
}
impl SkinTestSnapshot {
    pub(in crate::canvas_wgpu::scene) fn dynamic_vertices(&self, page: usize) -> Vec<u32> {
        self.resources.sources.pages[page]
            .iter()
            .flat_map(|group| group.rows.iter().map(|row| row.address[0]))
            .collect()
    }
    pub(in crate::canvas_wgpu::scene) fn pages(&self) -> usize {
        self.resources.pages.len()
    }
    pub(in crate::canvas_wgpu::scene) fn vertices(
        &self,
        page: usize,
    ) -> (&wgpu::Buffer, &ResourceLease) {
        let p = self.resources.pages[page].as_ref().unwrap();
        (&p.vertices.buffer, &p.vertices.lease)
    }
    pub(in crate::canvas_wgpu::scene) fn positions(
        &self,
        page: usize,
    ) -> (&wgpu::Buffer, &ResourceLease) {
        let p = self.resources.pages[page].as_ref().unwrap();
        (&p.positions.buffer, &p.positions.lease)
    }
    pub(in crate::canvas_wgpu::scene) fn morph_buffers(
        &self,
    ) -> Vec<(&wgpu::Buffer, &ResourceLease)> {
        self.resources
            .morphs
            .iter()
            .map(|(_, b)| (&b.buffer, &b.lease))
            .collect()
    }
    pub(in crate::canvas_wgpu::scene) fn geometry_bytes(&self) -> u64 {
        self.resources
            .pages
            .iter()
            .flatten()
            .map(|p| p.vertices.lease.bytes() + p.positions.lease.bytes())
            .sum::<u64>()
            + self
                .resources
                .morphs
                .iter()
                .map(|(_, b)| b.lease.bytes())
                .sum::<u64>()
            + self
                .previous
                .iter()
                .flatten()
                .map(|p| p.lease.bytes())
                .sum::<u64>()
    }
    pub(in crate::canvas_wgpu::scene) fn table_bytes(&self) -> u64 {
        self.resources
            .influences
            .iter()
            .flatten()
            .map(|(_, p)| p.lease.bytes())
            .sum()
    }
    pub(in crate::canvas_wgpu::scene) fn ready(&self) -> bool {
        self.resources
            .ready
            .load(std::sync::atomic::Ordering::Acquire)
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn test_skin_snapshot(&self) -> Option<SkinTestSnapshot> {
        let resources = self.skinning.resources.clone()?;
        let previous = self.skinning.history.as_ref().map_or_else(
            || Arc::from([]),
            |SkinHistoryCandidate { previous, .. }| previous.clone(),
        );
        Some(SkinTestSnapshot {
            resources,
            previous,
        })
    }
}
