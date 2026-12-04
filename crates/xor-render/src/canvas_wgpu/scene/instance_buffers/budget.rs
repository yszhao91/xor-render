//! 场景表预算的纯准入；GPU Scene、Attribute与fallback材质Uniform使用同一账号。
use super::super::instance_binding::INSTANCE_STRIDE;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    scene::resources::buffers::BufferUploadPlan,
};
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu::scene) type BufferLeaseParts = [Option<ResourceLease>; 6];

pub(in crate::canvas_wgpu::scene) struct AttributeBufferPlan {
    pub(super) upload: Option<BufferUploadPlan>,
    pub(super) replacement: Option<ResourceLease>,
    pub(super) recovery_seed: Option<ResourceLease>,
    pub(super) budget: ResourceBudget,
}

pub(in crate::canvas_wgpu::scene) fn seed_parts(storage: bool, bounds: bool) -> [Option<u64>; 6] {
    if storage {
        [
            Some(112),
            Some(16),
            Some(16),
            Some(super::super::gpu_scene::TABLE_STRIDES[3]),
            Some(crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE),
            bounds.then_some(32),
        ]
    } else {
        [Some(INSTANCE_STRIDE), None, None, None, None, None]
    }
}

/// 新作用域入口在任何PSO或buffer创建前拒绝固定种子；raw入口首计划仍照实拒绝欠额。
pub(in crate::canvas_wgpu) fn validate_seed_budget(
    _device: &wgpu::Device,
    storage: bool,
    bounds: bool,
    limit: u64,
) -> Result<(), CanvasRenderError> {
    let bytes = seed_parts(storage, bounds).into_iter().flatten().sum();
    if bytes > limit {
        return Err(CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU场景表缓冲",
            requested_bytes: bytes,
            reserved_bytes: 0,
            max_bytes: limit,
        });
    }
    Ok(())
}

/// 普通扩容只收实际替换；恢复先收全部最小seed，不抵扣旧GPU/cache/host未来释放。
pub(in crate::canvas_wgpu::scene) fn reserve_parts(
    budget: &ResourceBudget,
    capacities: [Option<u64>; 6],
    seeds: Option<[Option<u64>; 6]>,
) -> Result<(BufferLeaseParts, Option<BufferLeaseParts>), CanvasRenderError> {
    let bytes = capacities
        .into_iter()
        .flatten()
        .chain(seeds.into_iter().flatten().flatten())
        .try_fold(0_u64, |sum, bytes| sum.checked_add(bytes))
        .ok_or_else(overflow)?;
    let mut reservation = budget.reserve(bytes).map_err(|error| match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU场景表缓冲",
            requested_bytes: bytes,
            reserved_bytes: required_bytes - bytes,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => overflow(),
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批场景表准入"),
    })?;
    let mut allocate = |sizes: [Option<u64>; 6]| {
        let mut leases = std::array::from_fn(|_| None);
        for (lease, size) in leases.iter_mut().zip(sizes) {
            *lease = size
                .map(|n| reservation.lease(n).map_err(|_| overflow()))
                .transpose()?;
        }
        Ok::<_, CanvasRenderError>(leases)
    };
    let recovery_seeds = seeds.map(&mut allocate).transpose()?;
    let replacements = allocate(capacities)?;
    debug_assert_eq!(reservation.remaining_bytes(), 0);
    Ok((replacements, recovery_seeds))
}

impl AttributeBufferPlan {
    pub(super) fn admit(
        upload: Option<BufferUploadPlan>,
        budget: &ResourceBudget,
        recovery: bool,
    ) -> Result<Self, CanvasRenderError> {
        let capacities = [
            upload.and_then(|p| p.new_capacity),
            None,
            None,
            None,
            None,
            None,
        ];
        let (mut leases, seeds) = reserve_parts(
            budget,
            capacities,
            recovery.then(|| seed_parts(false, false)),
        )?;
        Ok(Self {
            upload,
            replacement: leases[0].take(),
            recovery_seed: seeds.and_then(|mut seeds| seeds[0].take()),
            budget: budget.clone(),
        })
    }
}

pub(in crate::canvas_wgpu::scene) fn overflow() -> CanvasRenderError {
    CanvasRenderError::SceneBufferCapacityExceeded {
        resource: "GPU场景表预算算术",
        required_bytes: u64::MAX,
        max_bytes: u64::MAX - 1,
    }
}
