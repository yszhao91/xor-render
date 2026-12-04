//! 纯root选择及真实frame owner准入；缺额度保持原GPU根遍历，不漏来源。
use super::super::maintenance::SpatialMaintenancePlan;
use crate::canvas_wgpu::{
    resource_budget::ResourceLease,
    scene::{SceneRenderer, resources::SceneUpdatePlan},
    views::FrameViewsPlan,
};
use crate::production::{
    SpatialCoarseGraphBuffer, SpatialCoarseGraphLayout, SpatialMaintenanceMode,
};
#[derive(Default)]
pub(in crate::canvas_wgpu) struct SpatialFramePlan {
    pub(super) rows: Vec<u32>,
    pub(super) counts: [u32; 16],
    pub(super) source: Option<ResourceLease>,
    pub(super) lease: Option<ResourceLease>,
    pub(super) cpu_lease: Option<ResourceLease>,
    pub(super) tested: u64,
    pub(super) rejected: u64,
    pub(super) active: bool,
    pub(super) deferred: bool,
    pub(super) graph: std::sync::Arc<SpatialCoarseGraphLayout>,
}
impl SpatialFramePlan {
    pub(in crate::canvas_wgpu) fn graph_layout(&self) -> &std::sync::Arc<SpatialCoarseGraphLayout> {
        &self.graph
    }
}
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_spatial_frame(
        &self,
        device: &wgpu::Device,
        future: &SceneUpdatePlan,
        views: &FrameViewsPlan,
        maintenance: &SpatialMaintenancePlan,
    ) -> SpatialFramePlan {
        let active = views
            .views()
            .iter()
            .any(|v| v.profile != crate::canvas::RenderCanvasProfile::Cad);
        let mut out = SpatialFramePlan {
            active,
            ..Default::default()
        };
        if !active
            || self.config.spatial_maintenance != SpatialMaintenanceMode::Incremental
            || !self.config.spatial_maintenance_settings.cpu_coarse_culling
            || maintenance.publishing()
            || !future.spatial_bounds_unchanged()
        {
            return out;
        }
        let Some(v) = &self.visibility else {
            return out;
        };
        let Some(tree) = v.scene.as_ref().and_then(|s| s.hierarchy.as_ref()) else {
            return out;
        };
        if v.scene
            .as_ref()
            .is_none_or(|s| s.bins == 0 || s.candidates == 0)
        {
            return out;
        }
        let roots = tree.tree.roots.len();
        let Some(words) = roots.checked_add(1).and_then(|n| n.checked_mul(16)) else {
            out.deferred = true;
            return out;
        };
        let Ok(mut cpu) = v.budget.reserve(words as u64 * 4) else {
            out.deferred = true;
            return out;
        };
        out.cpu_lease = cpu.lease(words as u64 * 4).ok();
        if out.cpu_lease.is_none()
            || out.rows.try_reserve_exact(words).is_err()
            || out.rows.capacity() > words
        {
            out.deferred = true;
            return out;
        }
        out.rows.resize(words, 0);
        for view in views.views() {
            if view.profile == crate::canvas::RenderCanvasProfile::Cad {
                continue;
            }
            let slot = view.output_slot as usize;
            let at = slot * (roots + 1);
            let bounds = super::view_bounds::bounds(*view);
            for (ordinal, &root) in tree.tree.roots.iter().enumerate() {
                out.tested += 1;
                if super::view_bounds::intersects(tree.tree.nodes[root as usize], bounds) {
                    out.rows[at + 1 + out.counts[slot] as usize] = ordinal as u32;
                    out.counts[slot] += 1;
                } else {
                    out.rejected += 1;
                }
            }
            out.rows[at] = out.counts[slot];
        }
        if out.rejected == 0 {
            out.rows.clear();
            return out;
        }
        let Some(bytes) = tree.capacity_bytes.checked_add(words as u64 * 4) else {
            out.deferred = true;
            return out;
        };
        let limits = device.limits();
        if bytes / 4 > u64::from(u32::MAX)
            || bytes
                > limits
                    .max_buffer_size
                    .min(limits.max_storage_buffer_binding_size)
        {
            out.deferred = true;
            return out;
        }
        let Ok(mut paid) = v.budget.reserve(bytes) else {
            out.deferred = true;
            return out;
        };
        let Ok(lease) = paid.lease(bytes) else {
            out.deferred = true;
            return out;
        };
        let source = tree.lease.clone();
        let layout = SpatialCoarseGraphLayout::new(
            SpatialCoarseGraphBuffer {
                allocation_id: source.id(),
                logical_bytes: source.bytes(),
            },
            SpatialCoarseGraphBuffer {
                allocation_id: lease.id(),
                logical_bytes: lease.bytes(),
            },
            roots as u32,
        );
        out.graph = std::sync::Arc::new(layout.expect("同版真实packed tree及16root rows"));
        out.source = Some(source);
        out.lease = Some(lease);
        out
    }
}
