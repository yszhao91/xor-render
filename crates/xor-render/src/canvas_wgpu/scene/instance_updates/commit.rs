//! 消费已准入的实例更新计划；保留原上传、缓存、边线与空间提交顺序。
use super::{DeltaInstancePlan, FullInstancePlan, InstanceChanges, SceneRenderer};
use crate::canvas_scene::CanvasSceneSnapshot;
use crate::canvas_wgpu::uploads::FrameUploads;
use web_time::Instant;

impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn commit_full_instance_update(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        scene: &CanvasSceneSnapshot,
        plan: FullInstancePlan,
    ) {
        let FullInstancePlan {
            changes,
            upload,
            bounds,
            spatial,
            ..
        } = plan;
        self.upload_instance_changes(encoder, uploads, changes, upload);
        if let Some(plan) = spatial {
            self.pending_resource_updates.spatial.tree_rebuilt = true;
            self.pending_resource_updates.spatial.build_cpu_ns = plan.build_cpu_ns();
            let capacity = plan.visibility_capacity_bytes;
            let hierarchy = plan.create(device);
            let visibility = self.visibility.as_mut().unwrap().scene.as_mut().unwrap();
            visibility.hierarchy = Some(hierarchy);
            visibility.capacity_bytes = capacity;
        }
        if let Some(bounds) = bounds {
            let started = Instant::now();
            let upload = self
                .instance_buffers
                .update_full_bounds(encoder, uploads, &bounds);
            self.pending_resource_updates.bounds_buffer_update_cpu_ns +=
                super::super::elapsed_ns(started);
            self.pending_resource_updates.bounds_upload_bytes += upload.bytes;
            self.bounds = bounds;
            self.pending_resource_updates.bounds_rebuilt = true;
            self.update_lighting(scene);
        }
    }

    pub(in crate::canvas_wgpu::scene) fn commit_delta_instance_update(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: DeltaInstancePlan,
    ) {
        let DeltaInstancePlan {
            changes,
            upload,
            bounds,
            materials,
            spatial,
            timing,
            ..
        } = plan;
        self.record_delta_plan_timing(&timing);
        if let Some(plan) = materials {
            let upload = self
                .instance_buffers
                .commit_material_delta(device, encoder, uploads, plan);
            self.record_delta_material_upload(&upload);
            if upload.reallocations > 0 {
                self.pending_resource_updates.material_bindings_created += self
                    .materials
                    .as_mut()
                    .expect("已有材质缓存")
                    .rebind_parameters(
                        device,
                        &self.pipelines.material_layout,
                        self.pipelines.coating_layout(),
                        self.pipelines.specular_layouts(),
                        self.instance_buffers
                            .material_buffer()
                            .expect("Storage 参数表"),
                        self.instance_buffers
                            .material_lease()
                            .expect("Storage 参数表容量凭证"),
                    );
            }
        }
        self.upload_instance_changes(encoder, uploads, changes, upload);
        if !bounds.is_empty() {
            let bounds_started = Instant::now();
            let upload =
                self.instance_buffers
                    .update_delta_bounds(encoder, uploads, &self.bounds, &bounds);
            self.pending_resource_updates.bounds_buffer_update_cpu_ns +=
                super::super::elapsed_ns(bounds_started);
            self.pending_resource_updates.bounds_upload_bytes += upload.bytes;
            self.pending_resource_updates.bounds_objects_updated += bounds.len() as u32;
            if let Some(plan) = spatial {
                let stats = &mut self.pending_resource_updates.spatial;
                stats.refit_cpu_ns += timing.refit_cpu_ns;
                stats.cpu_refit_nodes_visited += plan.nodes_visited;
                stats.cpu_refit_leaf_references_tested += plan.leaf_references_tested;
                stats.cpu_refit_dense_lookup_capacity_bytes += plan.dense_lookup_capacity_bytes;
                let started = Instant::now();
                stats.uploaded_node_bytes += self
                    .visibility
                    .as_mut()
                    .unwrap()
                    .scene
                    .as_mut()
                    .unwrap()
                    .hierarchy
                    .as_mut()
                    .unwrap()
                    .commit_refit(encoder, uploads, plan);
                stats.upload_cpu_ns += super::super::elapsed_ns(started);
            }
            let started = Instant::now();
            self.pending_resource_updates.bounds_nodes_visited += self.bounds.commit(bounds);
            self.pending_resource_updates
                .preparation
                .delta_bounds_commit_cpu_ns += super::super::elapsed_ns(started);
        }
    }

    fn upload_instance_changes(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        changes: InstanceChanges,
        upload: super::super::instance_buffers::InstanceUploadPlan,
    ) {
        self.mesh.shadow_caster_opt_in_count = changes.shadow_caster_opt_in_count();
        for (slot, instance) in &changes.writes {
            self.mesh.replace_instance(*slot as usize, *instance);
        }
        let started = Instant::now();
        let stats = self
            .instance_buffers
            .commit_delta_upload(encoder, uploads, &self.mesh, upload);
        self.pending_resource_updates.instance_buffer_update_cpu_ns +=
            super::super::elapsed_ns(started);
        self.pending_resource_updates.instance_upload_bytes += stats.bytes;
        self.pending_resource_updates.instance_write_calls += stats.calls;
        self.pending_resource_updates.instance_records_updated += stats.records;
        let started = Instant::now();
        self.instance_cache.commit(changes);
        self.pending_resource_updates
            .preparation
            .instance_cache_commit_cpu_ns += super::super::elapsed_ns(started);
    }
}
