//! 整批只准入一次；票据在纯计划分出，身份耗尽也在GPU变更前拒绝。
use super::layout::capacity_overflow;
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    CanvasRenderError,
};

pub(in crate::canvas_wgpu::scene) fn admit(
    budget: &ResourceBudget,
    capacities: &[u64],
) -> Result<Vec<ResourceLease>, CanvasRenderError> {
    let bytes = capacities.iter().try_fold(0_u64, |sum, &value| {
        sum.checked_add(value).ok_or_else(capacity_overflow)
    })?;
    let mut reservation = budget.reserve(bytes).map_err(|error| match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "环境照明资源",
            requested_bytes: bytes,
            reserved_bytes: required_bytes.saturating_sub(bytes),
            max_bytes: limit_bytes,
        },
        _ => capacity_overflow(),
    })?;
    let mut leases = Vec::with_capacity(capacities.len());
    for &capacity in capacities {
        // 部分分票失败时Vec和Reservation一同Drop，不能留下半份收费。
        leases.push(
            reservation
                .lease(capacity)
                .map_err(|_| capacity_overflow())?,
        );
    }
    debug_assert_eq!(reservation.remaining_bytes(), 0);
    drop(reservation);
    Ok(leases)
}

/// 一张RGBA16F全景的可拆行暂存合同，覆盖部分起点/256对齐/整块尾碎片。
/// 必须在任何write前bytes=0整次prepare全部前缀+本计划，除末块外均为max_chunk。
/// 前缀每张纹理已计自身弃尾、每Buffer copy已计对齐；不能用实际bytes替代前缀计划。
pub(super) fn upload_staging(
    extent: [u32; 2],
    max_chunk: u64,
    limits: &wgpu::Limits,
) -> Result<u64, CanvasRenderError> {
    let [width, height] = extent;
    let row = u64::from(width)
        .checked_mul(8)
        .ok_or_else(capacity_overflow)?;
    let stride = row
        .checked_add(255)
        .and_then(|n| n.checked_div(256))
        .and_then(|n| n.checked_mul(256))
        .ok_or_else(capacity_overflow)?;
    if width == 0
        || height == 0
        || max_chunk > limits.max_buffer_size
        || !max_chunk.is_multiple_of(4)
        || stride > max_chunk
        || stride > u64::from(u32::MAX)
    {
        return Err(CanvasRenderError::InvalidEnvironment {
            reason: "HDR暂存行/块范围不满足实际上传池与设备限制",
        });
    }
    let rows = u64::from(height);
    let per_chunk = max_chunk / stride;
    let crossings = (rows - 1) / per_chunk;
    stride
        .checked_mul(rows)
        .and_then(|n| n.checked_add(stride - 1))
        .and_then(|n| n.checked_add(255))
        .and_then(|n| {
            (max_chunk % stride)
                .checked_mul(crossings)
                .and_then(|tail| n.checked_add(tail))
        })
        .ok_or_else(capacity_overflow)
}
