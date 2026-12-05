//! 完整计划的未来 Buffer 视图，恢复使用获准空基线而非旧容量。
use super::super::geometry_pages::GeometryPageCapacity;
use super::{SceneResourceBase, SceneResourcePlan};
use crate::canvas_wgpu::scene::{
    mesh::SceneMesh, resources::scene_update::PlannedSceneCapacityView, SceneRenderer,
};
use std::sync::Arc;

impl SceneResourcePlan {
    pub(in crate::canvas_wgpu) fn named_graph(&self) -> Option<(u64, u64, bool)> {
        self.material_binding_plan.named_graph()
    }
    pub(in crate::canvas_wgpu) fn control_graph(
        &self,
    ) -> &Arc<[crate::canvas_wgpu::scene::terrain::control::ControlGraphEntry]> {
        self.material_binding_plan.controls.graph()
    }
    /// 完整场景替换只借原producer准入票据；尚未创建GPU Buffer。
    pub(in crate::canvas_wgpu::scene) fn draw_count_args_lease(
        &self,
    ) -> Option<&crate::canvas_wgpu::resource_budget::ResourceLease> {
        self.visibility_plan
            .as_ref()
            .map(|plan| plan.draw_count_args_lease())
    }

    /// 完整计划的未来根已在CPU装配中求得，不借当前场景缓存。
    pub(in crate::canvas_wgpu::scene) fn bounds_root(
        &self,
    ) -> Option<crate::canvas_wgpu::scene::bounds::SceneAabb> {
        self.bounds.root()
    }
    pub(in crate::canvas_wgpu) fn material_sampling_layout(&self) -> &Arc<[[u32; 72]]> {
        self.material_binding_plan.sampling_layout()
    }
    pub(in crate::canvas_wgpu) fn material_specular_layout(&self) -> &Arc<[[u32; 32]]> {
        self.material_binding_plan.specular_layout()
    }
    pub(in crate::canvas_wgpu) fn material_surface_sampling_graph(
        &self,
    ) -> &Arc<[crate::production::MaterialGraphSurfaceSampling]> {
        self.material_binding_plan.surface_sampling_graph()
    }
    pub(in crate::canvas_wgpu) fn material_coating_layout(&self) -> &Arc<[[u32; 44]]> {
        self.material_binding_plan.coating_layout()
    }

    pub(in crate::canvas_wgpu) fn skin_rest_lease(
        &self,
        slot: usize,
    ) -> &crate::canvas_wgpu::resource_budget::ResourceLease {
        self.geometry_plan.skin_rest_lease(slot)
    }
    /// 恢复调用方仍使用旧恢复 checkpoint；普通 Full 仅未绑定时才 stamp。
    pub(in crate::canvas_wgpu) fn admit_identity_scope(
        &mut self,
    ) -> Result<(), crate::canvas_wgpu::CanvasRenderError> {
        self.instance_plan.admit_recovery_scope()
    }

    pub(in crate::canvas_wgpu::scene) fn mesh(&self) -> &SceneMesh {
        &self.next_mesh
    }

    pub(in crate::canvas_wgpu::scene) fn geometry_capacities(&self) -> &[GeometryPageCapacity] {
        self.geometry_plan.capacities()
    }

    pub(in crate::canvas_wgpu::scene) fn geometry_layout(&self) -> &Arc<[GeometryPageCapacity]> {
        self.geometry_plan.layout()
    }

    pub(in crate::canvas_wgpu::scene) fn capacity_view(
        &self,
        current: &SceneRenderer,
    ) -> PlannedSceneCapacityView {
        let mut view = PlannedSceneCapacityView::current(current);
        if self.base == SceneResourceBase::AuthoritativeRebuild {
            // 恢复未来容量与实际分配票据共用种子，不能沿用旧Meta16 ABI。
            let seeds =
                crate::canvas_wgpu::scene::instance_buffers::budget::seed_parts(true, false);
            view = view.with_storage(std::array::from_fn(|index| {
                seeds[index].expect("Storage五表都有实际种子容量")
            }));
        }
        // 聚合值只用于summary，单Buffer/M1/FrameGraph必须借每页capacity目录。
        view.vertices = self
            .geometry_plan
            .capacities()
            .iter()
            .map(|page| page.vertices)
            .sum();
        view.indices = self
            .geometry_plan
            .capacities()
            .iter()
            .map(|page| page.indices)
            .sum();
        // Attributes 不提供 Storage 绑定；实际布局能力由 ScenePipelines 独立传递。
        let sizes = self
            .instance_plan
            .planned_storage_capacities(view.storage())
            .unwrap_or([0; 5]);
        view.bounds = self
            .instance_plan
            .planned_bounds_capacity(if self.base == SceneResourceBase::AuthoritativeRebuild {
                32
            } else {
                view.bounds
            })
            .unwrap_or(0);
        view.lod_rows = self.instance_plan.lod_input_rows();
        view.with_storage(sizes)
    }
}
