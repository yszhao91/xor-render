//! 已获准计划的唯一提交；无晚预算/Result，也不重建Scene权威。
use super::super::SceneRenderer;
use super::{
    owners::{BackgroundOwner, GlassState, GlassViewOwner, UniformOwner},
    plan::{GlassFramePlan, OwnerPlan},
};
use crate::canvas_wgpu::{CanvasRenderError, views::FrameViewsPlan};
use std::sync::Arc;
impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn scene_glass_demand(
        &self,
        scene: &super::super::resources::SceneUpdatePlan,
        glass: &GlassFramePlan,
    ) -> super::super::pipeline::glass::GlassDemand {
        glass.demand(scene.mesh(self))
    }
    pub(in crate::canvas_wgpu) fn plan_scene_glass(
        &self,
        device: &wgpu::Device,
        scene: &super::super::resources::SceneUpdatePlan,
        views: &FrameViewsPlan,
    ) -> Result<GlassFramePlan, CanvasRenderError> {
        GlassFramePlan::plan(
            device,
            &self.glass,
            scene.mesh(self),
            scene.glass_instance_writes(),
            views,
            &self.target_budget,
            self.instance_buffers.resource_budget(),
            false,
            scene.catalog_changed(),
            scene.glass_material_writes(),
            |draw| scene.glass_material_parameters(self, draw),
            scene.glass_graph_buffers(self),
        )
    }
    pub(in crate::canvas_wgpu) fn plan_recovery_glass(
        &self,
        device: &wgpu::Device,
        scene: &super::super::resources::SceneResourcePlan,
        views: &FrameViewsPlan,
    ) -> Result<GlassFramePlan, CanvasRenderError> {
        GlassFramePlan::plan(
            device,
            &self.glass,
            scene.mesh(),
            &[],
            views,
            &self.target_budget,
            self.instance_buffers.resource_budget(),
            true,
            true,
            &[],
            |draw| {
                let mesh = scene.mesh();
                mesh.instance_materials
                    .get(draw as usize)
                    .and_then(|slot| mesh.material_parameters.get(*slot as usize))
                    .copied()
            },
            scene.glass_graph_buffers(),
        )
    }
    pub(in crate::canvas_wgpu) fn commit_glass(
        &mut self,
        device: &wgpu::Device,
        plan: GlassFramePlan,
    ) {
        self.glass.active = plan.active;
        if !plan.active {
            if !plan.keep_previous {
                let program = self.glass.program.take();
                self.glass = GlassState {
                    program,
                    ..Default::default()
                };
            }
            return;
        }
        let install = |value: Option<(OwnerPlan<UniformOwner>, u64, Arc<[u8]>)>, label| {
            value.map(|(plan, stride, bytes)| match plan {
                OwnerPlan::Ready(v) => v,
                OwnerPlan::Reserved(lease) => {
                    UniformOwner::create(device, stride, bytes, lease, label)
                }
            })
        };
        self.glass.uniforms = install(plan.uniform, "Xor clipped玻璃view32");
        self.glass.metric = install(plan.metric, "Xor 冷厚度逆度量64");
        self.glass.rows = plan.rows;
        self.glass.graph = plan.graph;
        self.glass.views = plan
            .views
            .into_iter()
            .map(|v| GlassViewOwner {
                slot: v.slot,
                packet: v.packet,
                background: v.ready.unwrap_or_else(|| {
                    BackgroundOwner::create(device, v.extent, v.leases.unwrap())
                }),
                bindings: std::array::from_fn(|_| None),
            })
            .collect();
    }
}
