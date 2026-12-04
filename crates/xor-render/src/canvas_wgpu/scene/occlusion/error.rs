//! producer局部错误；根集成映射既有结构化容量错误，不隐藏预算拒绝。
use crate::canvas_wgpu::resource_budget::ResourceBudgetError;

#[derive(Debug)]
pub(in crate::canvas_wgpu::scene) enum OcclusionProducerError {
    InvalidInput(&'static str),
    CapacityOverflow,
    DeviceCapacity {
        resource: &'static str,
        bytes: u64,
        limit: u64,
    },
    Budget {
        requested_bytes: u64,
        error: ResourceBudgetError,
    },
}

pub(super) fn checked_buffer(
    limits: &wgpu::Limits,
    resource: &'static str,
    bytes: u64,
    storage: bool,
) -> Result<u64, OcclusionProducerError> {
    let limit = if storage {
        limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size)
            / 4
            * 4
    } else {
        limits.max_buffer_size / 4 * 4
    };
    if bytes == 0 || !bytes.is_multiple_of(4) || bytes > limit {
        return Err(OcclusionProducerError::DeviceCapacity {
            resource,
            bytes,
            limit,
        });
    }
    Ok(bytes)
}

pub(super) fn sum(bytes: impl IntoIterator<Item = u64>) -> Result<u64, OcclusionProducerError> {
    bytes.into_iter().try_fold(0_u64, |total, n| {
        total
            .checked_add(n)
            .ok_or(OcclusionProducerError::CapacityOverflow)
    })
}
