//! 每帧独立目录；GPU复制旧树前缀和排列，不让held A/B覆盖同一root选择。
use super::SpatialFramePlan;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease, scene::SceneRenderer, uploads::FrameUploads,
};
pub(in crate::canvas_wgpu::scene::visibility) struct SpatialFrameOwner {
    pub(in crate::canvas_wgpu::scene::visibility) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene::visibility) source: ResourceLease,
    pub(in crate::canvas_wgpu::scene::visibility) lease: ResourceLease,
    pub(in crate::canvas_wgpu::scene::visibility) counts: [u32; 16],
}
impl SpatialFrameOwner {
    pub(in crate::canvas_wgpu::scene::visibility) fn copy(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        tree: &super::super::HierarchyState,
    ) -> u64 {
        assert!(self.source.same_allocation(&tree.lease));
        // header.word6由本frame immutable初始化，两个Copy明确跳过，不复制N项CPU数据。
        encoder.copy_buffer_to_buffer(tree.buffer(), 0, &self.buffer, 0, 24);
        encoder.copy_buffer_to_buffer(
            tree.buffer(),
            28,
            &self.buffer,
            28,
            tree.capacity_bytes - 28,
        );
        uploads.retain_frame_resource(self.source.clone());
        uploads.retain_frame_resource(self.lease.clone());
        tree.capacity_bytes - 4
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_spatial_frame(
        &mut self,
        device: &wgpu::Device,
        plan: SpatialFramePlan,
    ) {
        if !plan.active {
            return;
        }
        let Some(v) = &mut self.visibility else {
            return;
        };
        v.spatial_frame = None;
        let stats = &mut self.pending_resource_updates.spatial;
        stats.coarse_roots_tested = plan.tested;
        stats.coarse_roots_rejected = plan.rejected;
        stats.maintenance_budget_deferred |= plan.deferred;
        let (Some(source), Some(lease)) = (plan.source, plan.lease) else {
            return;
        };
        let tree = v
            .scene
            .as_ref()
            .and_then(|s| s.hierarchy.as_ref())
            .expect("同版joint tree");
        assert!(source.same_allocation(&tree.lease));
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor immutable per-frame CPU root tasks"),
            size: lease.bytes(),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        {
            let mut mapped = buffer.slice(..).get_mapped_range_mut();
            mapped
                .slice(24..28)
                .copy_from_slice(&((source.bytes() / 4) as u32).to_le_bytes());
            let at = source.bytes() as usize;
            mapped
                .slice(at..at + plan.rows.len() * 4)
                .copy_from_slice(bytemuck::cast_slice(&plan.rows));
        }
        buffer.unmap();
        stats.coarse_frame_copy_bytes = 0;
        v.spatial_frame = Some(SpatialFrameOwner {
            buffer,
            source,
            lease,
            counts: plan.counts,
        });
    }
    pub(in crate::canvas_wgpu) fn reset_spatial_maintenance(&mut self) {
        if let Some(v) = &mut self.visibility {
            v.maintenance = Default::default();
            v.spatial_frame = None;
        }
    }
}
