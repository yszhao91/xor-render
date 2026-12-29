//! 全部Result与费用在业务Scope/Copy前完成；取消保旧owner和原重建协议。
use super::{uniform, ScreenAoState};
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{
        resource_budget::{ResourceBudget, ResourceLease},
        views::FrameViewsPlan,
        CanvasRenderError,
    },
    production::{ProductionRendererConfig, ScreenAoMode},
};
pub(in crate::canvas_wgpu) enum ScreenAoFramePlan {
    NoRender,
    Disabled,
    Reuse,
    Replace {
        stride: u32,
        lease: ResourceLease,
        scratch: Option<ResourceLease>,
    },
}
pub(in crate::canvas_wgpu) fn active(
    config: ProductionRendererConfig,
    views: &FrameViewsPlan,
) -> bool {
    config.screen_ao == ScreenAoMode::Ssao
        && views
            .views()
            .iter()
            .any(|v| v.profile != RenderCanvasProfile::Cad)
}
impl ScreenAoState {
    /// 同原target账本预付Uniform；纹理由同一FrameTargetLayout整批准入。
    pub(in crate::canvas_wgpu) fn plan(
        &self,
        device: &wgpu::Device,
        budget: &ResourceBudget,
        config: ProductionRendererConfig,
        views: &FrameViewsPlan,
    ) -> Result<ScreenAoFramePlan, CanvasRenderError> {
        config.screen_ao_settings.validate().map_err(|reason| {
            CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason,
            }
        })?;
        if !views.has_renderable_views() {
            return Ok(ScreenAoFramePlan::NoRender);
        }
        if !active(config, views) {
            return Ok(ScreenAoFramePlan::Disabled);
        }
        let (stride, bytes) = uniform::capacity(&device.limits())?;
        let extra = super::tile::bytes(views, &device.limits());
        if self.uniform.as_ref().is_some_and(|u| {
            u.stride == stride && u.scratch.as_ref().map_or(0, |(_, l)| l.bytes()) == extra
        }) {
            return Ok(ScreenAoFramePlan::Reuse);
        }
        let mut reservation = budget.reserve(bytes + extra).map_err(|_| {
            CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "SSAO逐view Uniform与滤波暂存",
                requested_bytes: bytes + extra,
                reserved_bytes: budget.used_bytes(),
                max_bytes: budget.limit_bytes(),
            }
        })?;
        let lease = reservation.lease(bytes).expect("SSAO完整费用已准入");
        let scratch = (extra > 0).then(|| reservation.lease(extra).expect("分块暂存已预付"));
        Ok(ScreenAoFramePlan::Replace {
            stride,
            lease,
            scratch,
        })
    }
    /// 没有晚到的reserve或失败分支；NoRender保留已付owner且不使用。
    pub(in crate::canvas_wgpu) fn commit(
        &mut self,
        device: &wgpu::Device,
        plan: ScreenAoFramePlan,
    ) {
        match plan {
            ScreenAoFramePlan::Replace {
                stride,
                lease,
                scratch,
            } => {
                self.bindings = None;
                self.uniform = Some(uniform::ScreenAoUniform::create(
                    device, stride, lease, scratch,
                ));
            }
            ScreenAoFramePlan::Disabled => self.bindings = None,
            ScreenAoFramePlan::NoRender | ScreenAoFramePlan::Reuse => {}
        }
    }
    pub(in crate::canvas_wgpu) fn current_bytes(&self) -> u64 {
        self.uniform.as_ref().map_or(0, |u| {
            u.lease.bytes() + u.scratch.as_ref().map_or(0, |(_, l)| l.bytes())
        })
    }
}
impl ScreenAoFramePlan {
    pub(in crate::canvas_wgpu) fn needs_program(&self) -> bool {
        matches!(self, Self::Reuse | Self::Replace { .. })
    }
    pub(in crate::canvas_wgpu) fn uniform_lease<'a>(
        &'a self,
        state: &'a ScreenAoState,
    ) -> Option<&'a ResourceLease> {
        match self {
            Self::Replace { lease, .. } => Some(lease),
            Self::Reuse => state.uniform.as_ref().map(|u| &u.lease),
            _ => None,
        }
    }
    pub(in crate::canvas_wgpu) fn staging_bytes(&self, views: &FrameViewsPlan) -> u64 {
        if !self.needs_program() {
            return 0;
        }
        views
            .views()
            .iter()
            .filter(|v| v.profile != RenderCanvasProfile::Cad)
            .count() as u64
            * 168
    }
}
