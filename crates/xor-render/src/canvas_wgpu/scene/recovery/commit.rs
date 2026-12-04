//! 消费全域获准恢复计划；不再reserve/prepare或解释可能失败的输入。
use super::{RecoveryInputs, SceneRecoveryPlan};
use crate::canvas_wgpu::{
    scene::{elapsed_ns, SceneMesh, SceneRenderer},
    uploads::FrameUploads,
};
use web_time::Instant;

impl SceneRenderer {
    /// 恢复使用同一计划的scope/布局与64B灯种子，禁止重新规划或另建账本。
    pub(in crate::canvas_wgpu) fn commit_scene_recovery(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        inputs: RecoveryInputs<'_>,
        mut plan: SceneRecoveryPlan,
    ) {
        let instances = plan.scene.create_initial_instance_buffers(device);
        let seed = plan.lights.take_recovery_seed();
        self.local_lighting.reset_resources_admitted(device, seed);
        self.geometry_pages = plan.scene.create_geometry_recovery_pages(device);
        self.instance_buffers = instances;
        self.uniform_bind_group = super::super::instance_binding::scene_bind_group(
            device,
            &self.pipelines,
            &self.view_uniforms,
            &self.instance_buffers,
        );
        self.reset_spatial_maintenance();
        if let Some(visibility) = &mut self.visibility {
            visibility.scene = None;
        }
        self.mesh = SceneMesh::default();
        if let Some(materials) = &mut self.materials {
            materials.reset_bindings_for_rebuild();
        }
        self.instance_cache.invalidate();
        // CPU准备事实属于本调用，清旧资源更新统计时仍应保留其计时。
        let preparation = std::mem::take(&mut self.pending_resource_updates.preparation);
        self.pending_resource_updates = Default::default();
        self.pending_resource_updates.preparation = preparation;

        let started = Instant::now();
        self.update_assets(device, queue, encoder, uploads, inputs.assets, plan.assets);
        self.preparation_mut().asset_update_cpu_ns = elapsed_ns(started);
        if let Some(gpu) = plan.lightmap.gpu {
            self.commit_lightmap_textures(device, encoder, uploads, gpu);
        }
        self.publish_lightmap_qualification(
            plan.lightmap.receivers,
            plan.lightmap.source,
            inputs.views.has_renderable_views(),
        );
        let started = Instant::now();
        let cpu_timings = plan.scene.cpu_timings();
        let paging_cpu_ns = plan.scene.mesh().geometry_paging_cpu_ns;
        self.commit_scene_resources(
            device,
            encoder,
            uploads,
            inputs.scene,
            inputs.gizmo_mode,
            plan.scene,
        );
        let commit_cpu_ns = elapsed_ns(started);
        // 恢复原来只观察commit；本批补同已完成Full计划，保持与分域真实包含关系。
        let total_cpu_ns = cpu_timings.recovery_total_ns(commit_cpu_ns);
        let diagnostics = self.preparation_mut();
        diagnostics.scene_resources_cpu_ns = total_cpu_ns;
        cpu_timings.record(diagnostics, total_cpu_ns, commit_cpu_ns, paging_cpu_ns);
        // 仅消费恢复前的获准计划；旧producer账本及在途读者完全保留。
        self.commit_scene_occlusion(device, plan.occlusion);
        self.commit_scene_lod(device, encoder, uploads, plan.lod);
        self.commit_scene_draw_count(plan.draw_count);
        self.commit_glass(device, plan.glass);
        let started = Instant::now();
        self.commit_light_frame(device, encoder, uploads, plan.lights);
        self.preparation_mut().lighting_update_cpu_ns = elapsed_ns(started);
        self.commit_environment_frame(device, queue, encoder, uploads, plan.environment);
        self.commit_scene_sheen(device, plan.sheen);
        self.commit_scene_reflection_probes(device, queue, encoder, uploads, plan.probes);
        self.commit_frame_targets(device, uploads, plan.targets);
        self.commit_surface_outputs(device, encoder, uploads, plan.surface_outputs);
        self.prepare_surface_bindings(device);
        self.commit_scene_screen_ao(device, plan.screen_ao);
        self.commit_shadow_resources(device, plan.shadows);
        self.commit_shadow_geometry(plan.shadow_geometry);
        self.commit_shadow_casters(device, plan.casters);
        let local_shadow_owners = plan.local_shadows.resource_leases(&self.local_shadows);
        let has_render = inputs.views.has_renderable_views();
        self.commit_scene_local_shadows(device, plan.local_shadows);
        self.commit_frame_graph(plan.graph);
        if has_render {
            self.local_shadow_graph_owners = local_shadow_owners;
        }
    }
}
