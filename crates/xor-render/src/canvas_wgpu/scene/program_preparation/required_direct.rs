//! 本次未来冷目录的Direct缺槽候选；原checked和最后identity边界共同发布。
use super::{
    super::{
        pipeline::{raster::SurfacePipelines, ScenePipelines},
        SceneRenderer,
    },
    budget::DirectReceipt,
};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) struct RequiredDirectStage {
    pub(super) receipt: DirectReceipt,
}
impl RequiredDirectStage {
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        scene: &ScenePipelines,
    ) -> SurfacePipelines {
        let started = web_time::Instant::now();
        let candidate = scene.surface.prepare_missing(
            device,
            &scene.shader,
            &scene.scene_layout,
            self.receipt.mask,
            false,
            scene.surface_sample_count(),
        );
        self.receipt.cpu_ns = super::super::elapsed_ns(started);
        candidate
    }
}
impl SceneRenderer {
    pub(super) fn stage_required_direct_surface(
        &self,
        mask: u8,
    ) -> Result<Option<RequiredDirectStage>, CanvasRenderError> {
        let prepared = self.pipelines.surface.prepared_mask();
        let receipt =
            self.program_budget
                .admit_direct(prepared, mask & !prepared, self.legacy_programs())?;
        Ok((receipt.mask != 0).then_some(RequiredDirectStage { receipt }))
    }
    pub(super) fn observe_required_direct_surface(
        &mut self,
        stage: Option<&RequiredDirectStage>,
        failed: bool,
    ) -> DirectReceipt {
        let receipt = stage.map_or_else(DirectReceipt::default, |stage| stage.receipt);
        self.program_budget.observe_direct(receipt, failed);
        receipt
    }
    pub(super) fn snapshot_required_direct_surface(&mut self, receipt: DirectReceipt) {
        let legacy = self.legacy_programs();
        self.program_budget.snapshot_direct(
            &mut self.diagnostics.scene_programs,
            self.pipelines.surface.prepared_mask(),
            legacy,
            receipt,
        );
    }
}
