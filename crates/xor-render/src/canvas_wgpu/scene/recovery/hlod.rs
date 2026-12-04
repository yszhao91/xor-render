//! 恢复HLOD从原完整未来Scene、LOD和材质候选取票据，不借取消代猜来源。
use super::*;
use crate::canvas_wgpu::scene::{HlodFrameInputs, HlodFramePlan, SceneRenderer};
impl SceneRecoveryPlan {
    pub(in crate::canvas_wgpu) fn plan_hlod(
        &self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        inputs: RecoveryInputs<'_>,
    ) -> Result<HlodFramePlan, CanvasRenderError> {
        let empty = std::collections::HashSet::new();
        renderer.plan_recovery_hlod(
            device,
            &self.scene,
            &self.lod,
            HlodFrameInputs {
                scene: inputs.scene,
                assets: inputs.assets,
                materials: Some(self.assets.hlod_material_library()),
                views: inputs.views,
                assets_changed: true,
                refresh_sources: true,
                changed_objects: &empty,
            },
        )
    }
    pub(in crate::canvas_wgpu) fn extend_hlod_graph(
        &mut self,
        renderer: &SceneRenderer,
        plan: &HlodFramePlan,
    ) -> Result<(), CanvasRenderError> {
        let old = std::mem::replace(&mut self.graph, super::super::SceneFrameGraphPlan::NoRender);
        self.graph = renderer.plan_hlod_frame_graph(old, plan)?;
        Ok(())
    }
}
