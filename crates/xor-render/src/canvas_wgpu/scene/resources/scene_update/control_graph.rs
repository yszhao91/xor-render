//! 完整未来控制目录来自同次租约计划，稳定帧借缓存的已合并Arc，不逐帧重扫资产。
use super::{SceneUpdatePlan, UpdateKind};
use crate::{
    canvas_wgpu::scene::{SceneRenderer, terrain::control},
    production::MaterialGraphLayout,
};
use std::sync::Arc;
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu) fn material_control_graph(
        &self,
        current: &SceneRenderer,
        layout: Arc<MaterialGraphLayout>,
        future_textures: bool,
    ) -> Arc<MaterialGraphLayout> {
        if let UpdateKind::Full(plan) = &self.kind {
            return control::combine(layout, plan.control_graph());
        }
        if future_textures {
            return control::combine(
                layout,
                current
                    .materials
                    .as_ref()
                    .expect("原缓存已准备")
                    .control_graph(),
            );
        }
        layout
    }
}
