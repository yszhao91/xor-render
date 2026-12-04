//! 在原槽位和几何上预检 k 个尚未写入快照的实例，沿同一兼容算法准入。
use super::*;
use crate::canvas_wgpu::scene::SceneRenderer;

impl SceneRenderer {
    pub(in crate::canvas_wgpu) fn compatible_projected_instances(
        &self,
        objects: &[(usize, CanvasSceneObject)],
        gizmo: CanvasGizmoMode,
    ) -> bool {
        let cache = &self.instance_cache;
        // HLOD 的来源证明仍走完整准入；失效槽位不能用旧 GPU 目录接收增量。
        cache.valid
            && cache.gizmo_mode == gizmo
            && self.mesh.hlod.groups.is_empty()
            && !self.instance_buffers.scope_reset_pending()
            && cache
                .collect_changes::<true>(
                    objects.iter().map(|(index, object)| (*index, Some(object))),
                    gizmo,
                    self.pipelines.storage_instances,
                    false,
                    Some((&self.mesh, &self.instance_buffers).into()),
                )
                .is_some()
    }
}
