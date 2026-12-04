//! 新表面层采样只借同次纯plan或当前真实目录；不clone逐帧资源表。
use super::{SceneUpdatePlan, UpdateKind};
use crate::{canvas_wgpu::scene::SceneRenderer, production::MaterialGraphSurfaceSampling};
use std::sync::Arc;
impl SceneUpdatePlan {
    pub(in crate::canvas_wgpu) fn material_surface_sampling_graph<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a Arc<[MaterialGraphSurfaceSampling]> {
        if let Some(plan) = &self.residency_bindings {
            return plan.surface_sampling_graph();
        }
        match &self.kind {
            UpdateKind::Full(plan) => plan.material_surface_sampling_graph(),
            _ => current
                .materials
                .as_ref()
                .expect("已准入材质cache")
                .surface_sampling_graph(),
        }
    }
}
