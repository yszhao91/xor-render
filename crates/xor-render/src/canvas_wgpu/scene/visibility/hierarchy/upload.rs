//! 当前版本空间节点的容量与上传；Delta 使用既有补丁重放/取消合同。
use super::{HierarchyState, SpatialRefit, SpatialTree};
use crate::canvas_wgpu::uploads::FrameUploads;
use wgpu::util::DeviceExt;

impl SpatialTree {
    pub(in crate::canvas_wgpu::scene::visibility) fn gpu_bytes(&self) -> u64 {
        (8 + self.nodes.len() * 12 + self.roots.len() + self.permutation.len()) as u64 * 4
    }

    pub(in crate::canvas_wgpu::scene::visibility) fn stats_bytes(&self) -> u64 {
        self.roots.len() as u64 * 16 * crate::canvas_wgpu::scene::MAX_VIEWPORTS as u64
    }

    fn words(&self, stats_offset: u64) -> Vec<u32> {
        let root_offset = 8 + self.nodes.len() * 12;
        let permutation_offset = root_offset + self.roots.len();
        let mut words = Vec::with_capacity(self.gpu_bytes() as usize / 4);
        words.extend_from_slice(&[
            self.nodes.len() as u32,
            (self.nodes.len() / 2) as u32,
            self.permutation.len().div_ceil(super::LEAF_ITEMS) as u32,
            self.roots.len() as u32,
            root_offset as u32,
            permutation_offset as u32,
            0,
            (stats_offset / 4) as u32,
        ]);
        words.extend_from_slice(bytemuck::cast_slice(&self.nodes));
        words.extend_from_slice(&self.roots);
        words.extend_from_slice(&self.permutation);
        words
    }
}

impl HierarchyState {
    pub(in crate::canvas_wgpu::scene::visibility) fn new(
        device: &wgpu::Device,
        tree: SpatialTree,
        stats_offset: u64,
        lease: crate::canvas_wgpu::resource_budget::ResourceLease,
    ) -> Self {
        let capacity_bytes = tree.gpu_bytes();
        debug_assert_eq!(lease.bytes(), capacity_bytes);
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Xor spatial BVH nodes and original draw permutation"),
            contents: bytemuck::cast_slice(&tree.words(stats_offset)),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
        });
        Self {
            tree,
            cpu_lease: None,
            warmup: None,
            refit_changed_sources: 0,
            buffer,
            capacity_bytes,
            lease,
            #[cfg(test)]
            stats_offset,
        }
    }

    pub(in crate::canvas_wgpu::scene::visibility) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }
    pub(in crate::canvas_wgpu::scene::visibility) fn roots(&self) -> u32 {
        self.tree.roots.len() as u32
    }
    pub(in crate::canvas_wgpu::scene) fn gpu_capacity_bytes(&self) -> u64 {
        self.capacity_bytes
    }
    pub(in crate::canvas_wgpu::scene) fn build_cpu_ns(&self) -> u64 {
        self.tree.build_cpu_ns
    }
    pub(in crate::canvas_wgpu::scene) fn cpu_capacity_bytes(&self) -> u64 {
        (self.tree.nodes.capacity() * 48
            + self.tree.permutation.capacity() * 4
            + self.tree.roots.capacity() * 4
            + self.tree.draw_sources.capacity() * 4
            + self.tree.source_offsets.capacity() * 4
            + self.tree.source_leaves.capacity() * 4) as u64
    }

    pub(in crate::canvas_wgpu::scene) fn plan_refit(
        &self,
        bounds: &crate::canvas_wgpu::scene::bounds::SceneBounds,
        changes: &crate::canvas_wgpu::scene::bounds::BoundsChanges,
    ) -> SpatialRefit {
        self.tree.plan_refit(bounds, changes)
    }

    pub(in crate::canvas_wgpu::scene) fn commit_refit(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: SpatialRefit,
    ) -> u64 {
        // 连续节点合并成一个暂存复制，CPU 只更新变化节点，不克隆整棵树。
        self.refit_changed_sources = self
            .refit_changed_sources
            .saturating_add(plan.changed_sources);
        let bytes = plan.writes.len() as u64 * 48;
        if bytes != 0 {
            // Scatter及线性Copy重放都保留实际目标树，纯读依赖不跟随NoRender。
            uploads.retain_resource(self.lease.clone());
        }
        let runs = plan
            .writes
            .windows(2)
            .filter(|w| w[0].0 + 1 != w[1].0)
            .count()
            + 1;
        if runs >= 256 && uploads.write_scattered(encoder, &self.buffer, 32, &plan.writes) {
            for (index, value) in plan.writes {
                self.tree.nodes[index] = value;
            }
            return bytes;
        }
        let mut at = 0;
        while at < plan.writes.len() {
            let first = plan.writes[at].0;
            let mut end = at + 1;
            while end < plan.writes.len() && plan.writes[end].0 == plan.writes[end - 1].0 + 1 {
                end += 1;
            }
            for &(index, value) in &plan.writes[at..end] {
                self.tree.nodes[index] = value;
            }
            uploads.write(
                encoder,
                &self.buffer,
                32 + first as u64 * 48,
                bytemuck::cast_slice(&self.tree.nodes[first..first + end - at]),
            );
            at = end;
        }
        bytes
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_stats(&self, view: u32) -> (u64, u64) {
        let bytes = self.tree.roots.len() as u64 * 16;
        (self.stats_offset + u64::from(view) * bytes, bytes)
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn test_root_links(&self) -> (&wgpu::Buffer, u64, u32) {
        (
            &self.buffer,
            64 + u64::from(self.tree.roots[0]) * 48,
            self.tree.nodes.len() as u32,
        )
    }
}
