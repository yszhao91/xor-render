//! 同一未来view资格和原基础Surface工厂；无额外目录、Owner或全局缓存。
use super::{
    super::{pipeline::raster::SurfacePipelines, SceneRenderer},
    budget::RequiredReceipt,
};
use crate::canvas::RenderCanvasProfile;
use crate::canvas_wgpu::{views::FrameViewsPlan, CanvasRenderError};
pub(super) struct RequiredSurfaceStage {
    pub(super) receipt: RequiredReceipt,
    mask: u8,
}
impl RequiredSurfaceStage {
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        scene: &super::super::pipeline::ScenePipelines,
    ) -> SurfacePipelines {
        let visible = scene.visible.as_ref().expect("原Visible能力已冻结");
        let started = web_time::Instant::now();
        let empty = SurfacePipelines::empty(
            scene.environment_flavor
                == super::super::environment::EnvironmentPipelineFlavor::LegacyModes,
        );
        let surface = visible.surface.as_ref().unwrap_or(&empty).prepare_missing(
            device,
            &scene.shader,
            &visible.surface_layout,
            self.mask,
            true,
            scene.surface_sample_count(),
        );
        self.receipt.cpu_ns = super::super::elapsed_ns(started);
        surface
    }
}
impl SceneRenderer {
    /// 资格只来自本帧原view计划；CAD仍恒Direct，专业族原visible能力不被改写。
    pub(in crate::canvas_wgpu) fn requires_visible_surface(&self, views: &FrameViewsPlan) -> bool {
        self.pipelines.visible.is_some()
            && views
                .views()
                .iter()
                .any(|view| view.profile != RenderCanvasProfile::Cad)
    }
    pub(super) fn stage_required_visible_surface(
        &self,
        needed: bool,
        mask: u8,
    ) -> Result<Option<RequiredSurfaceStage>, CanvasRenderError> {
        let Some(visible) = self.pipelines.visible.as_ref() else {
            return Ok(None);
        };
        let prepared = visible
            .surface
            .as_ref()
            .map_or(0, SurfacePipelines::prepared_mask);
        let mask = if needed { mask & !prepared } else { 0 };
        let legacy = self.legacy_programs();
        let factor = if legacy { 2 } else { 1 };
        let requested = mask.count_ones() * factor;
        let receipt = self.program_budget.admit_required(
            prepared.count_ones() * factor,
            requested,
            legacy,
        )?;
        Ok((requested > 0).then_some(RequiredSurfaceStage { receipt, mask }))
    }
    pub(super) fn observe_required_visible_surface(
        &mut self,
        stage: Option<&RequiredSurfaceStage>,
        failed: bool,
    ) -> RequiredReceipt {
        let receipt = stage.map_or_else(RequiredReceipt::default, |stage| stage.receipt);
        self.program_budget.observe_required(receipt, failed);
        receipt
    }
    pub(super) fn publish_required_visible_surface(&mut self, surface: Option<SurfacePipelines>) {
        if let Some(surface) = surface {
            let visible = self.pipelines.visible.as_mut().expect("原Visible能力存在");
            if let Some(old) = &mut visible.surface {
                old.publish_missing(surface);
            } else {
                visible.surface = Some(surface);
            }
        }
    }
    pub(super) fn snapshot_required_visible_surface(&mut self, receipt: RequiredReceipt) {
        let capable = self.pipelines.visible.is_some();
        let legacy = self.legacy_programs();
        let prepared = self
            .pipelines
            .visible
            .as_ref()
            .and_then(|v| v.surface.as_ref())
            .map_or(0, SurfacePipelines::prepared_mask);
        self.program_budget.snapshot_required(
            &mut self.diagnostics.scene_programs,
            prepared.count_ones() * if legacy { 2 } else { 1 },
            capable,
            legacy,
            receipt,
        );
    }
}
