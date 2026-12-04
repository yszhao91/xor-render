//! Storage表实际分配/Copy/Scatter与镜像提交；计划准入保持独立。
use super::{TableBase, TablePlan, TableUpload, ranges};
use crate::canvas_wgpu::{resource_budget::ResourceLease, uploads::FrameUploads};
use bytemuck::Pod;
use std::ops::Range;

pub(in crate::canvas_wgpu::scene::gpu_scene) struct StorageTable<T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene::gpu_scene) capacity: u64,
    pub(in crate::canvas_wgpu::scene::gpu_scene) values: Vec<T>,
    pub(in crate::canvas_wgpu::scene::gpu_scene) label: &'static str,
    pub(in crate::canvas_wgpu::scene) lease: ResourceLease,
}

impl<T: Pod + PartialEq> StorageTable<T> {
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn new(
        device: &wgpu::Device,
        label: &'static str,
        lease: ResourceLease,
    ) -> Self {
        let capacity = std::mem::size_of::<T>() as u64;
        debug_assert_eq!(lease.bytes(), capacity);
        Self {
            buffer: create_buffer(device, label, capacity),
            capacity,
            values: Vec::new(),
            label,
            lease,
        }
    }

    pub(in crate::canvas_wgpu::scene::gpu_scene) fn base(&self) -> TableBase<'_, T> {
        TableBase {
            capacity: self.capacity,
            values: &self.values,
            label: self.label,
        }
    }

    pub(in crate::canvas_wgpu::scene::gpu_scene) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: TablePlan<T>,
        replacement: Option<ResourceLease>,
    ) -> TableUpload {
        let mut stats = TableUpload::default();
        debug_assert_eq!(
            plan.upload.new_capacity,
            replacement.as_ref().map(ResourceLease::bytes)
        );
        if let Some(capacity) = plan.upload.new_capacity {
            self.buffer = create_buffer(device, self.label, capacity);
            self.capacity = capacity;
            self.lease = replacement.expect("新表必须持有同次整批准入凭证");
            stats.reallocations = 1;
        }
        for range in plan.ranges {
            stats += self.write(encoder, uploads, &plan.values, range);
        }
        self.values = plan.values;
        stats
    }

    /// 调用方已验证所有索引和数值；只更新本表变化字段，不重传同对象的其他表。
    pub(in crate::canvas_wgpu::scene::gpu_scene) fn update(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        writes: Vec<(usize, T)>,
    ) -> TableUpload {
        if !writes.is_empty() {
            uploads.retain_resource(self.lease.clone());
        }
        let dirty = ranges(writes.iter().map(|(index, _)| *index));
        let copies_before = uploads.copy_commands;
        let scattered =
            dirty.len() >= 256 && uploads.write_scattered(encoder, &self.buffer, 0, &writes);
        let changed = writes.len();
        for (index, value) in writes {
            self.values[index] = value;
        }
        if scattered {
            return TableUpload {
                bytes: (changed * std::mem::size_of::<T>()) as u64,
                calls: uploads.copy_commands - copies_before,
                records: changed as u32,
                ..Default::default()
            };
        }
        let mut stats = TableUpload::default();
        for range in dirty {
            stats += self.write(encoder, uploads, &self.values, range);
        }
        stats
    }

    fn write(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        values: &[T],
        range: Range<usize>,
    ) -> TableUpload {
        if range.is_empty() {
            return TableUpload::default();
        }
        uploads.retain_resource(self.lease.clone());
        let bytes = bytemuck::cast_slice(&values[range.clone()]);
        let before = uploads.copy_commands;
        uploads.write(
            encoder,
            &self.buffer,
            (range.start * std::mem::size_of::<T>()) as u64,
            bytes,
        );
        TableUpload {
            bytes: bytes.len() as u64,
            calls: uploads.copy_commands - before,
            reallocations: 0,
            records: range.len() as u32,
            ..Default::default()
        }
    }
}

pub(in crate::canvas_wgpu::scene::gpu_scene) fn create_buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}
