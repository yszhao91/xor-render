//! 提前映射新实际target票据；Reuse借当前配对owner，禁止猜未来id。
use super::super::{SceneRenderer, resources::TargetFramePlan, targets::AttachmentRole};
use super::{ScreenAoFramePlan, frame};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan},
    production::{
        AuxiliaryGraphFormat as F, AuxiliaryGraphLayout, AuxiliaryGraphTexture,
        ScreenAoGraphLayout, ScreenAoGraphUniform, ScreenAoGraphView,
    },
};
use std::sync::Arc;
impl SceneRenderer {
    /// Root在同一target/Uniform联合准入后、Scope/Copy前调用。
    pub(in crate::canvas_wgpu) fn plan_screen_ao_graph_layout(
        &self,
        plan: &ScreenAoFramePlan,
        target: &TargetFramePlan,
        views: &FrameViewsPlan,
        auxiliary: &AuxiliaryGraphLayout,
    ) -> Result<Arc<ScreenAoGraphLayout>, CanvasRenderError> {
        if !frame::active(self.config, views) || !plan.needs_program() {
            return Ok(Arc::default());
        }
        let extent = match target {
            TargetFramePlan::Replace { layout, .. } => layout.extent(),
            TargetFramePlan::Reuse => self.targets.as_ref().map(|t| [t.width, t.height]).unwrap(),
            TargetFramePlan::NoRender => return Ok(Arc::default()),
        };
        let texture = |role| {
            let lease = match target {
                TargetFramePlan::Replace { allocations, .. } => {
                    allocations.get(role).unwrap().lease()
                }
                TargetFramePlan::Reuse => self
                    .targets
                    .as_ref()
                    .unwrap()
                    .screen_ao_allocation(role)
                    .unwrap()
                    .lease(),
                TargetFramePlan::NoRender => unreachable!(),
            };
            AuxiliaryGraphTexture {
                allocation_id: lease.id(),
                logical_bytes: lease.bytes(),
                format: F::R8Unorm,
            }
        };
        let lease = plan.uniform_lease(&self.screen_ao).unwrap();
        let stride = match plan {
            ScreenAoFramePlan::Replace { stride, .. } => *stride,
            _ => self.screen_ao.uniform.as_ref().unwrap().stride,
        };
        let uniform = ScreenAoGraphUniform {
            allocation_id: lease.id(),
            logical_bytes: lease.bytes(),
            stride: u64::from(stride),
        };
        let raw = texture(AttachmentRole::ScreenAoRaw);
        let filtered = texture(AttachmentRole::ScreenAoFiltered);
        let entries = views
            .views()
            .iter()
            .filter(|v| v.profile != RenderCanvasProfile::Cad)
            .map(|v| ScreenAoGraphView {
                output_slot: v.output_slot,
                rect: v.rect,
            })
            .collect::<Vec<_>>();
        let current = self.graph.screen_ao_layout();
        if current.views() == entries
            && current.raw() == Some(raw)
            && current.filtered() == Some(filtered)
            && current.uniform() == Some(uniform)
            && auxiliary.views().iter().all(|v| v.extent == extent)
        {
            return Ok(current.clone());
        }
        ScreenAoGraphLayout::new(extent, entries, raw, filtered, uniform, auxiliary)
            .map(Arc::new)
            .map_err(|_| CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "SSAO同版图目录准入失败",
            })
    }
}
