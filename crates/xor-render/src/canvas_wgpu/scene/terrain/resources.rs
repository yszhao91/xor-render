//! 新目录与原LOD一个joint生命周期；mapped初始化不入普通上传重放。
use super::{catalog::TerrainCatalog, layout};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct TerrainResourcePlan {
    pub(super) rows: Arc<[super::catalog::TerrainPatchGpu]>,
    pub(super) leases: [ResourceLease; 3],
    pub(super) maximum_level: u32,
}
pub(in crate::canvas_wgpu::scene) struct TerrainVisibility {
    pub(super) buffers: [wgpu::Buffer; 3],
    pub(super) leases: [ResourceLease; 3],
    pub(super) maximum_level: u32,
    pub(super) bindings: Option<super::bindings::TerrainBindings>,
}
impl TerrainVisibility {
    /// 从实际 Buffer 描述核对原三份票据；这笔费用属于同一 LOD 预算域。
    pub(in crate::canvas_wgpu::scene) fn actual_capacity_bytes(&self) -> u64 {
        let sizes = self.buffers.each_ref().map(wgpu::Buffer::size);
        debug_assert_eq!(sizes, self.leases.each_ref().map(ResourceLease::bytes));
        sizes.into_iter().sum()
    }
}
impl TerrainResourcePlan {
    pub(in crate::canvas_wgpu::scene) fn new(
        limits: &wgpu::Limits,
        catalog: &TerrainCatalog,
        budget: &ResourceBudget,
    ) -> Result<Option<Self>, CanvasRenderError> {
        if catalog.rows.is_empty() {
            return Ok(None);
        }
        let sizes = layout::sizes(limits, catalog.rows.len())?;
        let bytes = sizes.iter().sum();
        let mut reservation = budget
            .reserve(bytes)
            .map_err(|e| crate::canvas_wgpu::scene::visibility::lod::budget_error(e, bytes))?;
        let mut leases = Vec::new();
        for bytes in sizes {
            leases.push(reservation.lease(bytes).map_err(|_| layout::invalid())?);
        }
        Ok(Some(Self {
            rows: catalog.rows.clone(),
            maximum_level: catalog.maximum_level,
            leases: leases.try_into().expect("三份地形目录/双scratch"),
        }))
    }
    pub(in crate::canvas_wgpu::scene) fn capacity_bytes(&self) -> u64 {
        self.leases.iter().map(ResourceLease::bytes).sum()
    }
    pub(in crate::canvas_wgpu::scene) fn create(self, device: &wgpu::Device) -> TerrainVisibility {
        let buffers = std::array::from_fn(|role| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Xor terrain paid patch or view scratch"),
                size: self.leases[role].bytes(),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: role == 0,
            });
            if role == 0 {
                buffer
                    .slice(..)
                    .get_mapped_range_mut()
                    .slice(..)
                    .copy_from_slice(bytemuck::cast_slice(&self.rows));
                buffer.unmap();
            }
            buffer
        });
        TerrainVisibility {
            buffers,
            leases: self.leases,
            maximum_level: self.maximum_level,
            bindings: None,
        }
    }
}
