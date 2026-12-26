//! AO 只消费原 Scene/Target 计划；正常和恢复入口共用同一准入与执行出口。
use super::super::{SceneFrameGraphPlan, SceneRenderer};
use super::ScreenAoFramePlan;
use crate::canvas_wgpu::{views::FrameViewsPlan, CanvasRenderError};
use crate::production::ScreenAoGraphLayout;
use std::sync::Arc;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn effect_config(
        &self,
    ) -> crate::production::ProductionRendererConfig {
        self.config
    }
    pub(in crate::canvas_wgpu) fn plan_scene_screen_ao(
        &self,
        device: &wgpu::Device,
        views: &FrameViewsPlan,
    ) -> Result<ScreenAoFramePlan, CanvasRenderError> {
        self.screen_ao
            .plan(device, &self.target_budget, self.config, views)
    }
    pub(in crate::canvas_wgpu) fn plan_screen_ao_frame_graph(
        &self,
        plan: SceneFrameGraphPlan,
        layout: Arc<ScreenAoGraphLayout>,
    ) -> Result<SceneFrameGraphPlan, CanvasRenderError> {
        let current = match &plan {
            SceneFrameGraphPlan::NoRender => return Ok(plan),
            SceneFrameGraphPlan::Reuse => &self.graph,
            SceneFrameGraphPlan::Replace(graph) => graph,
        };
        // 时域历史交换会重编译基础图，但保留原 AO 资源目录。附件同版不代表
        // 两个生产通道仍在执行序列中，否则主图复用尚未绘制的深度，地表会发黑。
        use crate::production::ProductionPass::{ScreenAo, ScreenAoFilter};
        if current.screen_ao_layout().as_ref() == layout.as_ref()
            && (!layout.enabled()
                || (current.passes().contains(&ScreenAo)
                    && current.passes().contains(&ScreenAoFilter)))
        {
            return Ok(plan);
        }
        let mut config = self.config;
        config.gpu_visibility = self.visibility.is_some()
            || current.mesh_lod_state() == crate::production::MeshLodGraphState::Render;
        config.gpu_spatial_visibility = self.diagnostics.capabilities.gpu_spatial_visibility;
        config.gpu_local_lights = self.local_lighting.compute.is_some();
        current
            .clone()
            .with_screen_ao_resources(config, layout)
            .map(|graph| SceneFrameGraphPlan::Replace(Box::new(graph)))
            .map_err(|_| CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "AO 与实际变形、表面和主图联合依赖无法获准",
            })
    }
    pub(in crate::canvas_wgpu) fn commit_scene_screen_ao(
        &mut self,
        device: &wgpu::Device,
        plan: ScreenAoFramePlan,
    ) {
        self.screen_ao.commit(device, plan);
    }
    pub(in crate::canvas_wgpu::scene) fn retain_screen_ao_graph_owner(&mut self) {
        self.screen_ao_graph_owner = if self.graph.screen_ao_layout().enabled() {
            let lease = &self
                .screen_ao
                .uniform
                .as_ref()
                .expect("AO 图必须有实际 Uniform")
                .lease;
            assert_eq!(
                self.graph
                    .screen_ao_layout()
                    .uniform()
                    .unwrap()
                    .allocation_id,
                lease.id()
            );
            Some(lease.clone())
        } else {
            None
        };
    }
    pub(in crate::canvas_wgpu::scene) fn prepare_screen_ao_execution(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut crate::canvas_wgpu::uploads::FrameUploads<'_>,
        views: &FrameViewsPlan,
    ) {
        let targets = self.targets.as_ref().expect("实际帧附件已提交");
        self.screen_ao.ensure_bindings(device, targets);
        self.screen_ao
            .write_params(encoder, uploads, self.config, views);
    }
}
