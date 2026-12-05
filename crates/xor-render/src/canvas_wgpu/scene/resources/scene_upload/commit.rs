//! 统一准入后的场景资源交换与上传；消费完整计划，不再执行可失败预检。

use super::{
    CanvasGizmoMode, CanvasSceneSnapshot, FrameUploads, SceneRenderer, SceneResourceBase,
    SceneResourcePlan,
};
impl SceneRenderer {
    /// 调用者已预留本计划的完整上传量；资产替换可先发生，但场景布局与身份必须保持。
    pub(in crate::canvas_wgpu) fn commit_scene_resources(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        plan: SceneResourcePlan,
    ) {
        let SceneResourcePlan {
            base,
            cpu_geometry_lease,
            next_mesh,
            bounds,
            geometry_plan,
            visibility_plan,
            instance_plan,
            mut material_binding_plan,
            staging_bytes: _,
            cpu_timings: _,
        } = plan;
        if let (Some(visibility), Some(plan)) = (&mut self.visibility, visibility_plan) {
            let plan = plan.create(device);
            if let Some(hierarchy) = &plan.hierarchy {
                self.pending_resource_updates.spatial.tree_rebuilt = true;
                self.pending_resource_updates.spatial.build_cpu_ns = hierarchy.build_cpu_ns();
            }
            visibility.scene = Some(plan);
        }
        self.bounds = bounds;
        self.pending_resource_updates.bounds_rebuilt = true;
        self.update_lighting(scene);
        self.mesh = next_mesh;
        self.cpu_preparation.commit(cpu_geometry_lease);
        self.instance_cache.capture(scene, &self.mesh, gizmo_mode);
        self.pending_resource_updates.mesh_rebuilt = true;
        let geometry_upload = self.geometry_pages.commit(
            device,
            encoder,
            uploads,
            &self.mesh.geometry_pages,
            geometry_plan,
        );
        let instance_started = web_time::Instant::now();
        let instance_upload =
            self.instance_buffers
                .commit(device, encoder, uploads, &self.mesh, instance_plan);
        if self.pipelines.storage_instances {
            // 装配索引只用于本次完整计划；持久表是数值唯一权威，避免陈旧镜像与重复存储。
            self.mesh.material_parameters = Vec::new();
            self.mesh.instance_materials = Vec::new();
        }
        self.pending_resource_updates.instance_buffer_update_cpu_ns += instance_started
            .elapsed()
            .as_nanos()
            .min(u128::from(u64::MAX))
            as u64;
        // 参数表容量变化后再创建资源绑定，保证 Fragment 读取当前版本的缓冲。
        self.pending_resource_updates.material_sampling_upload_bytes +=
            material_binding_plan.commit_normals(device, encoder, uploads);
        self.pending_resource_updates.material_upload_bytes += material_binding_plan.commit_named(
            self.materials.as_mut().expect("材质缓存已初始化"),
            device,
            encoder,
            uploads,
        );
        let material_preparation = self
            .materials
            .as_mut()
            .expect("更新场景前必须初始化材质缓存")
            .prepare_batches(
                device,
                &self.pipelines.material_layout,
                self.pipelines.coating_layout(),
                self.pipelines.specular_layouts(),
                &self.mesh.batches,
                self.instance_buffers
                    .material_buffer()
                    .zip(self.instance_buffers.material_lease()),
                material_binding_plan,
            );
        self.pending_resource_updates.material_bindings_created +=
            material_preparation.bindings_created;
        self.pending_resource_updates.material_sampling_upload_bytes +=
            material_preparation.sampling_upload_bytes;
        // 资源重建后同步替换绑定，不能让 Shader 继续读取已经退役的缓冲区。
        if self.pipelines.storage_instances
            && (instance_upload.reallocations > 0
                || base == SceneResourceBase::AuthoritativeRebuild)
        {
            self.uniform_bind_group = crate::canvas_wgpu::scene::instance_binding::scene_bind_group(
                device,
                &self.pipelines,
                &self.view_uniforms,
                &self.instance_buffers,
            );
        }
        self.pending_resource_updates.vertex_upload_bytes += geometry_upload.vertex_bytes;
        self.pending_resource_updates.index_upload_bytes += geometry_upload.index_bytes;
        self.pending_resource_updates.bounds_upload_bytes += instance_upload.bounds_bytes;
        self.pending_resource_updates.instance_upload_bytes += instance_upload.bytes;
        self.pending_resource_updates.instance_records_updated += instance_upload.records;
        self.pending_resource_updates.instance_write_calls += instance_upload.calls;
        self.pending_resource_updates.material_upload_bytes +=
            instance_upload.material_bytes + material_preparation.parameter_upload_bytes;
        self.pending_resource_updates.material_write_calls += instance_upload.material_calls;
        self.pending_resource_updates.material_copy_commands +=
            instance_upload.material_copy_commands;
        self.pending_resource_updates.buffer_reallocations +=
            geometry_upload.reallocations + instance_upload.reallocations;
    }
}
