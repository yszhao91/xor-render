//! O(k) 实例 Delta 应用；验证阶段不修改状态，提交阶段不复制完整场景。

mod compatible;
mod planning;
use super::WgpuCanvasRenderer;
use crate::canvas_scene::{CanvasDeltaError, CanvasInstanceDelta};
impl WgpuCanvasRenderer {
    /// 完整快照提交也会递增该修订；调用者先读取修订再构建 Delta。
    pub const fn scene_revision(&self) -> u64 {
        self.scene_revision
    }

    /// 原子应用位姿/选择/内联表面当前值；这里只遍历变化对象，GPU 计划在编码前完成。
    /// GUI/AI/CLI 的业务修改仍由宿主既有场景事务授权，此 API 只接收渲染投影。
    pub fn apply_instance_delta(
        &mut self,
        delta: &CanvasInstanceDelta,
    ) -> Result<(), CanvasDeltaError> {
        let resolved = planning::plan(
            &self.scene_snapshot,
            &self.object_indices,
            self.scene_revision,
            delta,
            self.scene_dirty,
        )?;
        // 先完成全部数值/身份验证，之后的提交不能因后续对象失败而部分生效。
        for planning::ResolvedUpdate {
            index,
            position,
            rotation,
            scale,
            selected,
            hovered,
            layers,
            lighting_layers,
            shadow_caster_policy,
            material_surface,
            transform_changed,
            pick_path,
        } in resolved
        {
            let object = &mut self.scene_snapshot.objects[index];
            let lightmap_source_changed = transform_changed
                || layers != object.layers
                || lighting_layers != object.lighting_layers
                || shadow_caster_policy != object.shadow_caster_policy
                || material_surface
                    .as_ref()
                    .is_some_and(|s| s != &object.material.inline_surface);
            if transform_changed
                || selected != object.selected
                || hovered != object.hovered
                || layers != object.layers
                || lighting_layers != object.lighting_layers
                || shadow_caster_policy != object.shadow_caster_policy
            {
                object.position = position;
                object.rotation_degrees = rotation;
                object.scale = scale;
                object.selected = selected;
                object.hovered = hovered;
                object.layers = layers;
                object.lighting_layers = lighting_layers;
                object.shadow_caster_policy = shadow_caster_policy;
                self.pending_instances.insert(index);
                self.lighting_dirty |= transform_changed;
            }
            if let Some(path) = pick_path {
                object.pick_path = path;
            }
            if let Some(surface) = material_surface {
                if object.material.inline_surface != surface {
                    object.material.inline_surface = surface;
                    self.pending_instances.insert(index);
                }
            }
            self.lightmap_source
                .invalidate_member(index, lightmap_source_changed);
        }
        self.scene_revision = delta.revision;
        Ok(())
    }
}
