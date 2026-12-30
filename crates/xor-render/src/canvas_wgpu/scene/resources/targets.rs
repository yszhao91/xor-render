//! 附件在业务提交前锁定可复用owner和新租约；创建只消费同版获准计划。
mod auxiliary_graph;
mod glass;
mod temporal_color;
mod temporal_post;
use super::super::{
    targets::{AdmittedTargetAllocations, FrameTargetLayout, FrameTargets},
    SceneRenderer, TargetBindings,
};
use crate::canvas_wgpu::{uploads::FrameUploads, CanvasRenderError};

#[derive(Debug)]
pub(in crate::canvas_wgpu) enum TargetFramePlan {
    /// 空clipped视图保当前附件，不新分配、不继承原附件读guard。
    NoRender,
    Reuse,
    Replace {
        layout: FrameTargetLayout,
        allocations: AdmittedTargetAllocations,
    },
}
impl TargetFramePlan {
    pub(in crate::canvas_wgpu) fn has_renderable_views(&self) -> bool {
        !matches!(self, Self::NoRender)
    }
}
impl SceneRenderer {
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn plan_frame_targets(
        &mut self,
        device: &wgpu::Device,
        requests: &[crate::canvas::RenderCanvasRequest],
        extent: [u32; 2],
    ) -> Result<TargetFramePlan, CanvasRenderError> {
        let views = crate::canvas_wgpu::views::FrameViewsPlan::plan(
            requests,
            extent,
            &crate::canvas_wgpu::camera::OrbitCamera::default(),
            u32::MAX,
        )?;
        self.plan_frame_targets_for_views(device, &views, extent)
    }
    /// 只有已闲置缓存GC可改变；拒绝保持active版本、dirty、身份和上传日志不变。
    pub(in crate::canvas_wgpu) fn plan_frame_targets_for_views(
        &mut self,
        device: &wgpu::Device,
        views: &crate::canvas_wgpu::views::FrameViewsPlan,
        extent: [u32; 2],
    ) -> Result<TargetFramePlan, CanvasRenderError> {
        if !views.has_renderable_views() {
            return Ok(TargetFramePlan::NoRender);
        }
        let outputs = views.auxiliary_outputs();
        let temporal_aa = views.views().iter().any(|view| view.temporal_aa);
        let screen_ao = super::super::screen_ao::frame_active(self.config, views);
        let bloom = self.config.bloom.enabled;
        let aa = self.config.spatial_aa == crate::production::SpatialAaMode::Fxaa;
        if self.targets.as_ref().is_some_and(|targets| {
            targets.matches(
                extent[0],
                extent[1],
                bloom,
                aa,
                self.config.scene_msaa.sample_count(),
            ) && targets.reactive_view().is_some() == temporal_aa
                && targets.screen_ao_enabled() == screen_ao
                && targets
                    .auxiliary
                    .as_ref()
                    .map_or(outputs.is_empty(), |aux| {
                        aux.matches_temporal(outputs, temporal_aa)
                    })
        }) {
            return Ok(TargetFramePlan::Reuse);
        }
        let layout = FrameTargetLayout::new_with_sampling(
            &device.limits(),
            extent,
            bloom,
            aa,
            self.config.scene_msaa,
        )?
        .with_auxiliary(outputs)?
        .with_temporal_aa(temporal_aa)?
        .with_screen_ao(screen_ao)?
        .with_surface_memo(super::super::surface_memo::active(
            &self.pipelines,
            outputs,
            temporal_aa,
        ))?
        .with_split(super::super::split_light::active(
            &self.pipelines,
            outputs,
            temporal_aa,
        ))?
        .with_deferred(super::super::split_light::deferred(
            &self.pipelines,
            outputs,
            temporal_aa,
        ))?;
        let layout = layout.with_direct_history(super::super::split_light::direct_history(
            &self.pipelines,
            outputs,
            temporal_aa,
        ))?;
        let layout = layout.with_direct_id(
            layout.direct_history && super::super::split_light::kernel::selected().id,
        )?;
        let layout = layout.with_wind_ids(
            layout.deferred && self.pipelines.split.as_ref().is_some_and(|p| p.wind_ids),
        )?;
        let allocations =
            AdmittedTargetAllocations::plan(&mut self.target_pool, &self.target_budget, layout)?;
        Ok(TargetFramePlan::Replace {
            layout,
            allocations,
        })
    }
    /// 全部准入完成后安装；本方法没有晚reserve或业务Result分支。
    pub(in crate::canvas_wgpu) fn commit_frame_targets(
        &mut self,
        device: &wgpu::Device,
        uploads: &mut FrameUploads<'_>,
        plan: TargetFramePlan,
    ) {
        match plan {
            TargetFramePlan::NoRender => return,
            TargetFramePlan::Reuse => {}
            TargetFramePlan::Replace {
                layout,
                allocations,
            } => {
                let targets =
                    FrameTargets::from_admitted(device, layout, allocations, &mut self.target_pool);
                let post = self.post.bindings(device, &targets);
                self.target_bindings = Some(TargetBindings {
                    split: self
                        .pipelines
                        .split
                        .as_ref()
                        .and_then(|p| p.bind(device, &targets)),
                    post,
                    temporal_color: false,
                    author_color: false,
                    _resource_leases: targets.resource_leases().to_vec(),
                });
                self.targets = Some(targets);
            }
        }
        self.targets
            .as_ref()
            .expect("有效附件计划已安装或复用")
            .retain_resources(uploads);
    }
}

impl SceneRenderer {
    /// 同帧显示层只借主图深度，不请求辅助输出或建立深度副本。
    pub(in crate::canvas_wgpu) fn guide_depth(&self) -> Option<(&wgpu::TextureView, bool)> {
        let frame = self.targets.as_ref()?;
        Some((&frame.depth, frame.scene_sample_count() > 1))
    }
}
