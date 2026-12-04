//! 所有descriptor来自已付费lease；图不成为第二资源owner。
use super::plan::{GlassFramePlan, OwnerPlan, UniformFramePlan};
use crate::{
    canvas_wgpu::CanvasRenderError,
    production::{
        AuxiliaryGraphFormat as F, AuxiliaryGraphTexture, GlassGraphBuffer, GlassGraphLayout,
        GlassGraphView,
    },
};
use std::sync::Arc;
fn buffer(v: &Option<UniformFramePlan>) -> GlassGraphBuffer {
    let (p, stride, _) = v.as_ref().unwrap();
    let l = match p {
        OwnerPlan::Ready(v) => &v.lease,
        OwnerPlan::Reserved(v) => v,
    };
    GlassGraphBuffer {
        allocation_id: l.id(),
        logical_bytes: l.bytes(),
        stride: *stride,
    }
}
pub(super) fn layout(
    plan: &GlassFramePlan,
    sampling: Arc<[GlassGraphBuffer]>,
) -> Result<Arc<GlassGraphLayout>, CanvasRenderError> {
    let views = plan
        .views
        .iter()
        .map(|v| {
            let l = v
                .ready
                .as_ref()
                .map_or_else(|| v.leases.as_ref().unwrap(), |v| &v.leases);
            let p = v.packet;
            GlassGraphView {
                output_slot: v.slot,
                rect: crate::canvas::PhysicalCanvasRect {
                    x: p.rect[0],
                    y: p.rect[1],
                    width: p.rect[2],
                    height: p.rect[3],
                },
                extent: [v.extent.width, v.extent.height],
                mip_count: v.extent.mip_count,
                color: AuxiliaryGraphTexture {
                    allocation_id: l[0].id(),
                    logical_bytes: l[0].bytes(),
                    format: F::Rgba16Float,
                },
                depth: AuxiliaryGraphTexture {
                    allocation_id: l[1].id(),
                    logical_bytes: l[1].bytes(),
                    format: F::R32Float,
                },
            }
        })
        .collect();
    GlassGraphLayout::new(
        views,
        buffer(&plan.uniform),
        buffer(&plan.metric),
        sampling.to_vec(),
    )
    .map(Arc::new)
    .map_err(|_| super::budget::invalid("玻璃实际资源图无效"))
}
