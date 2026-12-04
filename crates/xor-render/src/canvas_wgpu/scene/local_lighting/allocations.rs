//! 纯计划将整个预留转换为未来实际allocation票据；joint图与commit必须复用同一组。
use super::{LightFramePlan, LightPlanningBase};
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceLease, scene::SceneRenderer};

#[derive(Clone)]
pub(super) struct LightViewAllocations {
    pub main: [ResourceLease; 3],
    pub directory: Option<[ResourceLease; 2]>,
}
pub(super) struct LightFrameAllocations {
    pub seed: Option<ResourceLease>,
    pub table: Option<ResourceLease>,
    pub views: Vec<LightViewAllocations>,
}

impl LightFramePlan {
    pub(super) fn allocate_tickets(
        &mut self,
        renderer: &SceneRenderer,
        base: LightPlanningBase,
    ) -> Result<(), CanvasRenderError> {
        let take = |reservation: &mut crate::canvas_wgpu::resource_budget::ResourceReservation,
                    bytes| {
            reservation
                .lease(bytes)
                .expect("全部未来灯资源已在同一次纯准入预留")
        };
        let seed = base.rebuilding().then(|| take(&mut self.reservation, 64));
        let table = self
            .table
            .as_ref()
            .filter(|t| t.capacity != base.table_capacity(renderer.local_lighting.table.capacity))
            .map(|t| take(&mut self.reservation, t.capacity));
        let lights = table
            .as_ref()
            .or(seed.as_ref())
            .unwrap_or(&renderer.local_lighting.table.lease)
            .clone();
        let mut views = Vec::with_capacity(self.views.len());
        for (slot, plan) in self.views.iter().enumerate() {
            let (main, directory) = if self.reused_views[slot] {
                renderer.local_lighting.views[slot].planned_leases()
            } else {
                let main = [
                    take(&mut self.reservation, plan.mask_bytes),
                    take(
                        &mut self.reservation,
                        super::super::light_clusters::PARAM_BYTES,
                    ),
                    lights.clone(),
                ];
                let directory = plan.directory.map(|d| {
                    [
                        take(&mut self.reservation, d.scratch_bytes),
                        take(&mut self.reservation, d.uniform_bytes),
                    ]
                });
                (main, directory)
            };
            assert!(main[2].same_allocation(&lights));
            views.push(LightViewAllocations { main, directory });
        }
        assert_eq!(self.reservation.remaining_bytes(), 0);
        self.allocations = Some(LightFrameAllocations { seed, table, views });
        self.graph = super::graph::layout(self)?;
        Ok(())
    }
}
