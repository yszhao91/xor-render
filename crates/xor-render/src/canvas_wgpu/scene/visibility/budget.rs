//! Visibility每次实际分配的全活描述容量；凭证与GPU所有权一一对应。
//! 不计输入对象表、LOD、驱动对齐或物理VRAM；复用FrameUploads的Copy/纯读合同。
#[cfg(test)]
mod tests;

use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease, ResourceReservation},
    uploads::FrameUploads,
};

/// 新生产构造器先检查固定params容量，尚未创建PSO/Buffer时即可明确拒绝。
/// 旧不可失败入口仍照实创建/收费，并在首个纯计划中拒绝欠额；两入口都不抬额度。
pub(in crate::canvas_wgpu) fn validate_seed_budget(
    device: &wgpu::Device,
    limit: u64,
) -> Result<(), CanvasRenderError> {
    let bytes = uniform_stride(device) * super::super::MAX_VIEWPORTS as u64;
    if bytes > limit {
        return Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU可见性缓冲",
            requested_bytes: bytes,
            reserved_bytes: 0,
            max_bytes: limit,
        });
    }
    Ok(())
}

pub(super) fn uniform_stride(device: &wgpu::Device) -> u64 {
    u64::from(device.limits().min_uniform_buffer_offset_alignment).max(256)
}

pub(super) struct DirectoryLeases {
    pub(super) scratch: ResourceLease,
    pub(super) scan_stages: ResourceLease,
    pub(super) catalog: ResourceLease,
    pub(super) visible: ResourceLease,
    pub(super) args: ResourceLease,
    /// 此Buffer只由draw_bindings持有GPU句柄，但实际完整descriptor仍收费。
    pub(super) bases: ResourceLease,
}

pub(super) struct VisibilityLeases {
    pub(super) directory: DirectoryLeases,
    pub(super) hierarchy: Option<ResourceLease>,
}

impl VisibilityLeases {
    /// 固定params已由独立种子收费；整批目录与可选树只准入一次，不抵扣未来退款。
    pub(super) fn reserve(
        budget: &ResourceBudget,
        sizes: [u64; 6],
        tree_bytes: Option<u64>,
    ) -> Result<Self, CanvasRenderError> {
        let bytes = sizes
            .into_iter()
            .chain(tree_bytes)
            .try_fold(0_u64, |sum, bytes| sum.checked_add(bytes))
            .ok_or_else(overflow)?;
        let mut reservation = reserve(budget, bytes)?;
        let mut lease = |bytes| reservation.lease(bytes).map_err(|_| overflow());
        let directory = DirectoryLeases {
            scratch: lease(sizes[0])?,
            scan_stages: lease(sizes[1])?,
            catalog: lease(sizes[2])?,
            visible: lease(sizes[3])?,
            args: lease(sizes[4])?,
            bases: lease(sizes[5])?,
        };
        let hierarchy = tree_bytes.map(&mut lease).transpose()?;
        debug_assert_eq!(reservation.remaining_bytes(), 0);
        Ok(Self {
            directory,
            hierarchy,
        })
    }
}

impl DirectoryLeases {
    /// Compute实际绑定目录/输出/扫描；bases只用于Raster，不能把纯读混进Copy日志。
    pub(super) fn retain_compute(&self, uploads: &mut FrameUploads<'_>) {
        for lease in [
            &self.scratch,
            &self.scan_stages,
            &self.catalog,
            &self.visible,
            &self.args,
        ] {
            uploads.retain_frame_resource(lease.clone());
        }
    }

    pub(super) fn retain_draw(&self, uploads: &mut FrameUploads<'_>) {
        for lease in [&self.visible, &self.bases, &self.args] {
            uploads.retain_frame_resource(lease.clone());
        }
    }
}

/// 初始固定params欠额必须先结构化拒绝；检查本身不消费预算或创建GPU目录。
pub(super) fn validate_seed(budget: &ResourceBudget) -> Result<(), CanvasRenderError> {
    drop(reserve(budget, 0)?);
    Ok(())
}

/// SpatialRebuild沿用六目录，只为新树建立收费身份；旧树最后owner未结束前不退款。
pub(super) fn reserve_tree(
    budget: &ResourceBudget,
    bytes: u64,
) -> Result<ResourceLease, CanvasRenderError> {
    reserve(budget, bytes)?.lease(bytes).map_err(|_| overflow())
}

pub(super) fn reserve(
    budget: &ResourceBudget,
    bytes: u64,
) -> Result<ResourceReservation, CanvasRenderError> {
    budget.reserve(bytes).map_err(|error| match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU可见性缓冲",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => overflow(),
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批Visibility准入"),
    })
}

fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "GPU Visibility预算算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}

#[cfg(test)]
impl super::GpuVisibility {
    /// 测试观察账本只克隆元数据，不人为强持GPU缓冲。
    pub(in crate::canvas_wgpu::scene) fn test_budget(&self) -> ResourceBudget {
        self.budget.clone()
    }
}
