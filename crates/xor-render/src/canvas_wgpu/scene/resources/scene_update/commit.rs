//! 所有域纯预检和上传准入成功后只消费计划，不再发生可失败容量计算。
use super::{SceneUpdatePlan, UpdateKind};
use crate::canvas_scene::{CanvasGizmoMode, CanvasSceneSnapshot};
use crate::canvas_wgpu::{scene::SceneRenderer, uploads::FrameUploads};

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn commit_scene_update(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
        plan: SceneUpdatePlan,
    ) {
        match plan.kind {
            UpdateKind::Clean => {}
            UpdateKind::Full(plan) => {
                self.commit_scene_resources(device, encoder, uploads, scene, gizmo, *plan)
            }
            UpdateKind::FullInstances(plan) => {
                self.commit_full_instance_update(device, encoder, uploads, scene, *plan)
            }
            UpdateKind::Delta(plan) => {
                self.commit_delta_instance_update(device, encoder, uploads, *plan)
            }
        }
        if let Some(mut bindings) = plan.residency_bindings {
            self.pending_resource_updates.material_upload_bytes += bindings.commit_named(
                self.materials.as_mut().expect("材质缓存已初始化"),
                device,
                encoder,
                uploads,
            );
            self.pending_resource_updates.material_sampling_upload_bytes +=
                bindings.commit_normals(device, encoder, uploads);
            let prepared = self
                .materials
                .as_mut()
                .expect("材质纹理事务已提交")
                .prepare_batches(
                    device,
                    &self.pipelines.material_layout,
                    self.pipelines.coating_layout(),
                    self.pipelines.specular_layouts(),
                    &self.mesh.batches,
                    self.instance_buffers
                        .material_buffer()
                        .zip(self.instance_buffers.material_lease()),
                    bindings,
                );
            self.pending_resource_updates.material_bindings_created += prepared.bindings_created;
            self.pending_resource_updates.material_upload_bytes += prepared.parameter_upload_bytes;
            self.pending_resource_updates.material_sampling_upload_bytes +=
                prepared.sampling_upload_bytes;
        }
        if let Some(normals) = plan.normal_updates {
            let commit = normals.commit(device, encoder, uploads);
            self.pending_resource_updates.material_sampling_upload_bytes +=
                commit.matrix_upload_bytes;
            self.pending_resource_updates.material_bindings_created += self
                .materials
                .as_mut()
                .expect("地形绑定随原材质缓存提交")
                .apply_terrain_normals(device, &self.pipelines.material_layout, commit, uploads);
        }
    }
}
