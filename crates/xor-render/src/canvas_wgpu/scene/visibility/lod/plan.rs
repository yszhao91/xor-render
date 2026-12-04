//! 候选域计划固定目录和base映射；不把一份原实例复制成多份持久ObjectRef。
use super::super::IndirectIndexMode;
use super::{
    abi::{LodCatalogInput, LodError, LodSource},
    layout::LodLayout,
    validation,
};
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
};

pub(in crate::canvas_wgpu::scene) struct LodResourcePlan {
    pub(in crate::canvas_wgpu::scene) capacity_bytes: u64,
    pub(in crate::canvas_wgpu::scene) staging_bytes: u64,
    pub(in crate::canvas_wgpu::scene) terrain:
        Option<crate::canvas_wgpu::scene::terrain::TerrainResourcePlan>,
    pub(super) layout: LodLayout,
    pub(super) sources: Vec<LodSource>,
    pub(super) errors: Vec<LodError>,
    pub(super) catalog: Vec<[u32; 8]>,
    pub(super) base_batches: Vec<u32>,
    /// 整批准入后立即形成的11份实际分配票据；create只能消费这份获准计划。
    pub(super) leases: [ResourceLease; 11],
}

impl LodResourcePlan {
    pub(in crate::canvas_wgpu::scene) fn terrain_graph_layout(
        &self,
        mask: u32,
    ) -> Result<Option<std::sync::Arc<crate::production::TerrainGraphLayout>>, CanvasRenderError>
    {
        self.terrain
            .as_ref()
            .map(|t| t.graph_layout(mask))
            .transpose()
    }
    pub(in crate::canvas_wgpu::scene) fn with_terrain(
        mut self,
        limits: &wgpu::Limits,
        catalog: &crate::canvas_wgpu::scene::terrain::catalog::TerrainCatalog,
        budget: &ResourceBudget,
    ) -> Result<Self, CanvasRenderError> {
        self.terrain =
            crate::canvas_wgpu::scene::terrain::TerrainResourcePlan::new(limits, catalog, budget)?;
        self.capacity_bytes = self
            .capacity_bytes
            .checked_add(self.terrain.as_ref().map_or(0, |t| t.capacity_bytes()))
            .ok_or_else(validation::overflow)?;
        if self.capacity_bytes > budget.limit_bytes() {
            return Err(validation::overflow());
        }
        Ok(self)
    }

    pub(in crate::canvas_wgpu::scene) fn hlod_catalog_lease(&self) -> &ResourceLease {
        &self.leases[2]
    }
    /// 未来LOD Args的原分配凭证；七Count费不进入本计划。
    pub(in crate::canvas_wgpu::scene) fn draw_count_args_lease(&self) -> &ResourceLease {
        &self.leases[5]
    }

    /// 使用未来实际几何/实例数据；调用前root必须验证资产与M1配置兼容。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn new(
        limits: &wgpu::Limits,
        input: LodCatalogInput<'_>,
        budget: &ResourceBudget,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_mode(limits, input, budget, IndirectIndexMode::default())
    }

    /// 整个目录与PSO使用同一固定模式；actual bases收费先于任何GPU创建。
    pub(in crate::canvas_wgpu::scene) fn new_with_mode(
        limits: &wgpu::Limits,
        input: LodCatalogInput<'_>,
        budget: &ResourceBudget,
        index_mode: IndirectIndexMode,
    ) -> Result<Self, CanvasRenderError> {
        let candidates = validation::validate(&input)?;
        let layout = LodLayout::with_choices(
            limits,
            [
                input.sources.len() as u64,
                input.errors.len() as u64,
                input.bins.len() as u64,
                candidates,
            ],
            input.terrain_choices.len() as u64,
            budget.limit_bytes(),
            index_mode,
        )?;
        let mut reservation = budget
            .reserve(layout.capacity_bytes)
            .map_err(|error| budget_error(error, layout.capacity_bytes))?;
        // 不等待commit分配身份；即使之后暂存/视图计划失败，退出也会逐项归还。
        let mut leases = Vec::with_capacity(layout.sizes.len());
        for bytes in layout.sizes {
            leases.push(
                reservation
                    .lease(bytes)
                    .map_err(|_| validation::overflow())?,
            );
        }
        let leases = leases.try_into().expect("固定11份LOD分配票据");
        debug_assert_eq!(reservation.remaining_bytes(), 0);
        let mut first = 0_u32;
        let mut end = 0_u32;
        let mut previous = None;
        let mut catalog = Vec::with_capacity((layout.sizes[2] / 32) as usize);
        let mut base_batches = Vec::with_capacity(input.bins.len());
        for bin in input.bins {
            let owner = (bin.base_batch, bin.level, bin.sources.start);
            if previous != Some(owner) {
                first = end;
                end = first
                    .checked_add(bin.sources.end - bin.sources.start)
                    .ok_or_else(validation::overflow)?;
                previous = Some(owner);
            }
            catalog.push([
                first,
                end,
                bin.geometry.triangles.start,
                bin.geometry.triangles.end - bin.geometry.triangles.start,
                bin.geometry.edges.start,
                bin.geometry.edges.end - bin.geometry.edges.start,
                bin.sources.start,
                bin.level,
            ]);
            base_batches.push(bin.base_batch);
        }
        debug_assert_eq!(u64::from(end), candidates);
        catalog.extend_from_slice(input.terrain_choices);
        Ok(Self {
            capacity_bytes: layout.capacity_bytes,
            staging_bytes: 0,
            terrain: None,
            layout,
            sources: input.sources.to_vec(),
            errors: input.errors.to_vec(),
            catalog,
            base_batches,
            leases,
        })
    }
}

pub(in crate::canvas_wgpu::scene) fn budget_error(
    error: ResourceBudgetError,
    requested_bytes: u64,
) -> CanvasRenderError {
    match error {
        ResourceBudgetError::Capacity {
            required_bytes,
            limit_bytes,
        } => CanvasRenderError::GpuResourceBudgetExceeded {
            resource: "GPU Mesh LOD全部存活Buffer",
            requested_bytes,
            reserved_bytes: required_bytes - requested_bytes,
            max_bytes: limit_bytes,
        },
        ResourceBudgetError::ArithmeticOverflow => validation::overflow(),
        ResourceBudgetError::ReservationExceeded { .. } => unreachable!("整批准入"),
    }
}
