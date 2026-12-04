//! 同一原Visibility/LOD账本的不可变帧目录；A/B不共享可写cut尾。
use super::cut::CutRow;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceLease},
    uploads::FrameUploads,
};
use std::sync::Arc;
pub(in crate::canvas_wgpu::scene) struct HlodCatalogOwner {
    pub(in crate::canvas_wgpu::scene) buffer: wgpu::Buffer,
    pub(in crate::canvas_wgpu::scene) lease: ResourceLease,
    pub(super) source: ResourceLease,
    rows: Arc<[CutRow]>,
    _host_lease: ResourceLease,
}
pub(super) enum CatalogPlan {
    Reuse(Arc<HlodCatalogOwner>),
    New {
        source: ResourceLease,
        lease: ResourceLease,
        host_lease: ResourceLease,
        rows: Arc<[CutRow]>,
    },
}
impl CatalogPlan {
    pub(super) fn plan(
        limits: &wgpu::Limits,
        budget: &ResourceBudget,
        source: &ResourceLease,
        rows: Arc<[CutRow]>,
        current: Option<&Arc<HlodCatalogOwner>>,
    ) -> Result<Self, CanvasRenderError> {
        if let Some(old) =
            current.filter(|o| o.source.same_allocation(source) && o.rows.as_ref() == rows.as_ref())
        {
            return Ok(Self::Reuse(old.clone()));
        }
        let bytes = source
            .bytes()
            .checked_add(rows.len() as u64 * 32)
            .ok_or_else(overflow)?;
        let max = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size)
            .min(usize::MAX as u64);
        if bytes > max || bytes / 32 > u64::from(u32::MAX) || !source.bytes().is_multiple_of(32) {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "HLOD原目录与cut完整绑定",
                required_bytes: bytes,
                max_bytes: max,
            });
        }
        let mut reservation = budget
            .reserve(bytes + rows.len() as u64 * 32)
            .map_err(|e| budget_error(e, bytes + rows.len() as u64 * 32))?;
        let lease = reservation.lease(bytes).map_err(|_| overflow())?;
        let host_lease = reservation
            .lease(rows.len() as u64 * 32)
            .map_err(|_| overflow())?;
        Ok(Self::New {
            source: source.clone(),
            lease,
            host_lease,
            rows,
        })
    }
    pub(super) fn leases(&self) -> [&ResourceLease; 2] {
        match self {
            Self::Reuse(o) => [&o.source, &o.lease],
            Self::New { source, lease, .. } => [source, lease],
        }
    }
    pub(super) fn create(self, device: &wgpu::Device) -> Arc<HlodCatalogOwner> {
        match self {
            Self::Reuse(owner) => owner,
            Self::New {
                source,
                lease,
                host_lease,
                rows,
            } => {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor immutable HLOD frame catalog and cut"),
                    size: lease.bytes(),
                    usage: wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_SRC
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: true,
                });
                buffer
                    .slice(..)
                    .get_mapped_range_mut()
                    .slice(source.bytes() as usize..)
                    .copy_from_slice(bytemuck::cast_slice(&rows));
                buffer.unmap();
                Arc::new(HlodCatalogOwner {
                    buffer,
                    lease,
                    source,
                    rows,
                    _host_lease: host_lease,
                })
            }
        }
    }
}
impl HlodCatalogOwner {
    #[cfg(test)]
    pub(super) fn host_bytes_for_test(&self) -> u64 {
        self._host_lease.bytes()
    }

    pub(in crate::canvas_wgpu::scene) fn matches(&self, lease: &ResourceLease) -> bool {
        self.source.same_allocation(lease)
    }
    /// 每次actual帧重新录同不可变prefix Copy；取消不能把未提交初始化标记为完成。
    pub(super) fn copy(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        source: &wgpu::Buffer,
        lease: &ResourceLease,
    ) -> u64 {
        assert!(self.source.same_allocation(lease));
        assert_eq!(source.size(), lease.bytes());
        encoder.copy_buffer_to_buffer(source, 0, &self.buffer, 0, source.size());
        uploads.retain_frame_resource(self.source.clone());
        uploads.retain_frame_resource(self.lease.clone());
        source.size()
    }
}
pub(super) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "HLOD目录算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}
pub(super) fn budget_error(
    error: crate::canvas_wgpu::resource_budget::ResourceBudgetError,
    bytes: u64,
) -> CanvasRenderError {
    match error {
        crate::canvas_wgpu::resource_budget::ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "HLOD原Visibility或LOD全活账本",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        _ => overflow(),
    }
}
