//! HZB与真实M1票据配对克隆；不暴露未计费的单独TextureView。
use super::{
    OcclusionFramePlan, OcclusionProducer,
    planning::{FrameAction, ViewAction},
};
use crate::canvas_wgpu::resource_budget::{ResourceBudget, ResourceLease};
use crate::production::{OcclusionQueryGraphTexture, OcclusionQueryGraphView};
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct HzbSnapshot {
    pub(in crate::canvas_wgpu::scene) view: wgpu::TextureView,
    pub(in crate::canvas_wgpu::scene) _texture: wgpu::Texture,
    pub(in crate::canvas_wgpu::scene) leases: [ResourceLease; 3],
}
impl OcclusionProducer {
    pub(in crate::canvas_wgpu::scene) fn query_budget(&self) -> ResourceBudget {
        self.budget.clone()
    }
    pub(in crate::canvas_wgpu::scene) fn planned_query_views(
        &self,
        plan: &OcclusionFramePlan,
    ) -> Vec<OcclusionQueryGraphView> {
        let FrameAction::Render { views, .. } = &plan.action else {
            return vec![];
        };
        views
            .iter()
            .enumerate()
            .map(|(ordinal, (v, action))| {
                let (layout, lease) = match action {
                    ViewAction::Reuse(i) => (&self.views[*i].layout, &self.views[*i].leases[1]),
                    ViewAction::New(layout, _, leases) => (layout, &leases[1]),
                };
                OcclusionQueryGraphView {
                    output_slot: v.slot,
                    producer_ordinal: ordinal as u32,
                    rect: v.rect,
                    source: OcclusionQueryGraphTexture {
                        allocation_id: lease.id(),
                        logical_bytes: lease.bytes(),
                        extent: layout.extent,
                        mip_count: layout.mips.len() as u32,
                    },
                }
            })
            .collect()
    }
    pub(in crate::canvas_wgpu::scene) fn query_snapshot(&self, slot: u32) -> Option<HzbSnapshot> {
        if !self.has_render_work() {
            return None;
        }
        let resources = self.views.iter().find(|v| v.slot == slot)?;
        Some(HzbSnapshot {
            view: resources._hzb.create_view(&Default::default()),
            _texture: resources._hzb.clone(),
            leases: resources.leases.clone(),
        })
    }
}
