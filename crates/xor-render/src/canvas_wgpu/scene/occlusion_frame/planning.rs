//! 读取Scene唯一CPU计划的未来mesh/整Buffer容量；预算与图预检都先于scope/replay。
use super::super::occlusion::{
    OcclusionPlanInputs, OcclusionViewDesc, ScenePipelineInputs, SeedInputCapacities,
};
use super::super::resources::geometry_pages::GeometryPageCapacity;
use super::super::{
    SceneRenderer,
    mesh::SceneMesh,
    resources::{PlannedSceneCapacityView, SceneUpdatePlan},
};
use super::{OcclusionFrameInputs, SceneOcclusionPlan, error};
use crate::canvas_wgpu::CanvasRenderError;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn plan_scene_occlusion(
        &self,
        device: &wgpu::Device,
        scene: &SceneUpdatePlan,
        inputs: OcclusionFrameInputs<'_>,
    ) -> Result<SceneOcclusionPlan, CanvasRenderError> {
        self.plan_occlusion_resources(
            device,
            scene.mesh(self),
            scene.capacity_view(self),
            scene.catalog_changed(),
            scene.geometry_capacities(self),
            inputs,
        )
    }

    /// 恢复同样借唯一Full计划，容量来自恢复空基线覆盖；不得先reset再做此调用。
    pub(in crate::canvas_wgpu::scene) fn plan_occlusion_resources(
        &self,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        capacities: PlannedSceneCapacityView,
        catalog_changed: bool,
        geometry_capacities: &[GeometryPageCapacity],
        inputs: OcclusionFrameInputs<'_>,
    ) -> Result<SceneOcclusionPlan, CanvasRenderError> {
        let mesh_revision = error::next_revision(self.occlusion_mesh_revision, catalog_changed)?;
        // 默认关闭不额外复制clipped请求/目录；实际启用才沿同一HDR规则生成视图。
        let views = if self.config.gpu_occlusion_producer {
            views(inputs.views)
        } else {
            Vec::new()
        };
        let producer = self
            .occlusion
            .plan(
                &device.limits(),
                device.features(),
                OcclusionPlanInputs {
                    enabled: self.config.gpu_occlusion_producer,
                    display_style: inputs.display_style,
                    storage_instances: self.pipelines.storage_instances,
                    mesh_revision,
                    mesh,
                    capacities: SeedInputCapacities {
                        transforms: capacities.transforms,
                        appearances: capacities.appearances,
                        references: capacities.references,
                        metadata: capacities.metadata,
                        materials: capacities.materials,
                    },
                    geometry_capacities,
                    extent: inputs.extent,
                    views: &views,
                },
            )
            .map_err(error::map)?;
        let consumer = self.occlusion_consumer.plan(
            device,
            &self.occlusion,
            &producer,
            inputs.views,
            self.config.gpu_occlusion_culling,
            // LOD替代普通Visibility所有者；两条实际消费者独立准入。
            self.config.gpu_occlusion_producer
                && (self.visibility.is_some() || inputs.lod.needs_program()),
            self.pipelines.surface_sample_count(),
        )?;
        Ok(SceneOcclusionPlan {
            consumer,
            producer,
            mesh_revision,
        })
    }

    /// 所有域prepare与scope成功后只创建已准入资源；不重新reserve、计划或返回业务错误。
    pub(in crate::canvas_wgpu) fn commit_scene_occlusion(
        &mut self,
        device: &wgpu::Device,
        plan: SceneOcclusionPlan,
    ) {
        self.occlusion.commit(
            device,
            plan.producer,
            ScenePipelineInputs {
                shader: &self.pipelines.shader,
                scene_layout: &self.pipelines.uniform_layout,
            },
        );
        self.occlusion_consumer
            .commit(device, &self.occlusion, plan.consumer);
        self.occlusion_mesh_revision = plan.mesh_revision;
    }
}

pub(super) fn views(views: &crate::canvas_wgpu::views::FrameViewsPlan) -> Vec<OcclusionViewDesc> {
    views
        .views()
        .iter()
        .map(|view| {
            let r = view.rect;
            OcclusionViewDesc {
                slot: view.output_slot,
                rect: [r.x, r.y, r.width, r.height],
            }
        })
        .collect()
}
