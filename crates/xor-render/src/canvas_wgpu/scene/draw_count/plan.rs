//! 原Visibility/LOD账本的一次七Buffer准入；plan不可Clone且create必须单次消费。
use super::{DrawCountCatalog, DrawCountLayout, DrawCountSourceKind, catalog::CatalogShape};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    scene::mesh::RouteRuns,
};
use std::sync::Arc;

pub(in crate::canvas_wgpu::scene) struct AdmittedDrawCountPlan {
    pub(in crate::canvas_wgpu::scene) source_kind: DrawCountSourceKind,
    pub(in crate::canvas_wgpu::scene) catalog: Arc<DrawCountCatalog>,
    pub(in crate::canvas_wgpu::scene) layout: DrawCountLayout,
    /// Entry/Run/Scratch/Packed/Count/Params/ScanStages，不包含原source Args lease。
    pub(in crate::canvas_wgpu::scene) leases: [ResourceLease; 7],
}

impl AdmittedDrawCountPlan {
    /// 首次或未来mesh替换：先无分配算容量/准入，再展开冷目录；空目录零新增Buffer。
    pub(in crate::canvas_wgpu::scene) fn new(
        limits: &wgpu::Limits,
        source_kind: DrawCountSourceKind,
        runs: &RouteRuns,
        bin_count: u32,
        actual_max_count: u32,
        budget: &ResourceBudget,
    ) -> Result<Option<Self>, CanvasRenderError> {
        let shape = CatalogShape::inspect(runs, bin_count, actual_max_count)?;
        if shape.commands == 0 {
            return Ok(None);
        }
        let layout = DrawCountLayout::from_shape(limits, shape)?;
        let leases = reserve(budget, source_kind, &layout)?;
        let catalog = DrawCountCatalog::build(runs, bin_count, actual_max_count)?;
        Ok(Some(Self {
            source_kind,
            catalog,
            layout,
            leases,
        }))
    }

    /// 相同冷目录但actual source Args换owner：整批COW，不提前抵扣旧BG/host费用。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn admit(
        limits: &wgpu::Limits,
        source_kind: DrawCountSourceKind,
        catalog: Arc<DrawCountCatalog>,
        budget: &ResourceBudget,
    ) -> Result<Self, CanvasRenderError> {
        let layout = DrawCountLayout::new(limits, &catalog)?;
        let leases = reserve(budget, source_kind, &layout)?;
        Ok(Self {
            source_kind,
            catalog,
            layout,
            leases,
        })
    }
}

fn reserve(
    budget: &ResourceBudget,
    source_kind: DrawCountSourceKind,
    layout: &DrawCountLayout,
) -> Result<[ResourceLease; 7], CanvasRenderError> {
    let mut reservation = budget
        .reserve(layout.capacity_bytes)
        .map_err(|error| budget_error(error, source_kind, layout.capacity_bytes))?;
    let mut leases = Vec::with_capacity(7);
    for bytes in layout.sizes {
        leases.push(
            reservation
                .lease(bytes)
                .map_err(|error| budget_error(error, source_kind, bytes))?,
        );
    }
    debug_assert_eq!(reservation.remaining_bytes(), 0);
    Ok(leases.try_into().expect("固定七份DrawCount实际分配票据"))
}

fn budget_error(
    error: ResourceBudgetError,
    source: DrawCountSourceKind,
    requested: u64,
) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: match source {
                DrawCountSourceKind::Visible => "GPU可见性缓冲",
                DrawCountSourceKind::Lod => "GPU Mesh LOD全部存活Buffer",
            },
            requested_bytes: requested,
            reserved_bytes: required_bytes - requested,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "GPU DrawCount预算算术",
            required_bytes: u64::MAX,
            max_bytes: u64::MAX - 1,
        },
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批DrawCount准入"),
    }
}
