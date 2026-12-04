//! 私有候选mapped逐项初始化；Ready前不成为任何GPU消费者的输入。
use super::{builder::BuildJob, *};
impl BuildJob {
    pub(super) fn initialize_gpu(&mut self, device: &wgpu::Device) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor bounded spatial rebuild immutable candidate"),
            size: self.gpu_lease.bytes(),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        let root_offset = 8 + self.leaf_base * 2 * 12;
        let header = [
            (self.leaf_base * 2) as u32,
            self.leaf_base as u32,
            self.draw_count.div_ceil(super::super::LEAF_ITEMS) as u32,
            self.root_count as u32,
            root_offset as u32,
            (root_offset + self.root_count) as u32,
            0,
            (self.stats_offset / 4) as u32,
        ];
        {
            let mut mapped = buffer.slice(..).get_mapped_range_mut();
            mapped
                .slice(0..32)
                .copy_from_slice(bytemuck::cast_slice(&header));
        }
        self.buffer = Some(buffer);
    }
    pub(super) fn step_gpu(
        &mut self,
        current: &SpatialTree,
        bounds: &crate::canvas_wgpu::scene::bounds::SceneBounds,
        limit: u32,
    ) -> u32 {
        let buffer = self.buffer.as_ref().expect("获准候选GPU先初始化").clone();
        let work = {
            let mut mapped = buffer.slice(..).get_mapped_range_mut();
            self.step(current, bounds, limit, Some(&mut mapped))
        };
        if self.ready() {
            buffer.unmap();
        }
        work
    }
    pub(super) fn into_hierarchy(self) -> HierarchyState {
        assert!(self.ready());
        let Self {
            tree,
            buffer,
            gpu_lease,
            cpu_lease,
            stats_offset,
            ..
        } = self;
        #[cfg(not(test))]
        let _ = stats_offset;
        let leaf_base = tree.nodes.len() / 2;
        HierarchyState {
            capacity_bytes: gpu_lease.bytes(),
            tree,
            buffer: buffer.expect("Ready候选同版buffer"),
            lease: gpu_lease,
            cpu_lease: Some(cpu_lease),
            warmup: Some(Warmup {
                cursor: leaf_base,
                leaves_done: false,
            }),
            refit_changed_sources: 0,
            #[cfg(test)]
            stats_offset,
        }
    }
}
pub(super) fn write(mapped: &mut wgpu::BufferViewMut, offset: usize, bytes: &[u8]) {
    mapped
        .slice(offset..offset + bytes.len())
        .copy_from_slice(bytes);
}
