//! 已消费几何上的位姿预检；不为一次鼠标预览复制完整场景或准备第二份网格。
use super::{planning, WgpuCanvasRenderer};
use crate::canvas_scene::{CanvasDeltaError, CanvasInstanceDelta};

impl WgpuCanvasRenderer {
    /// 尝试沿原实例计划原子应用纯 TRS 更新。false 表示需要完整候选，且保持原输入。
    /// 世界调用方须先按原坐标 Owner 投影到当前 world_frame，并保证来源/配置未变。
    /// 这里只确认原几何可复用；真实 GPU 编码、提交与宿主 publication ACK 仍独立。
    pub fn try_apply_transform_delta(
        &mut self,
        delta: &CanvasInstanceDelta,
    ) -> Result<bool, CanvasDeltaError> {
        if self.scene_dirty
            || self.assets_dirty
            || !self.pending_instances.is_empty()
            || self.scene.cpu_preparation.pending
            || self.lightmap_source.proof.is_some()
            || delta.updates.iter().any(|u| {
                u.selected.is_some()
                    || u.hovered.is_some()
                    || u.layers.is_some()
                    || u.lighting_layers.is_some()
                    || u.shadow_caster_policy.is_some()
                    || u.material_surface.is_some()
            })
        {
            return Ok(false);
        }
        let resolved = planning::plan(
            &self.scene_snapshot,
            &self.object_indices,
            self.scene_revision,
            delta,
            false,
        )?;
        // 仅复制 k 个改变对象；来源目录、瓦片顶点及完整场景保持原持有者。
        let projected = resolved
            .into_iter()
            .map(|u| {
                let mut object = self.scene_snapshot.objects[u.index].clone();
                object.position = u.position;
                object.rotation_degrees = u.rotation;
                object.scale = u.scale;
                if let Some(path) = u.pick_path {
                    object.pick_path = path;
                }
                (u.index, object)
            })
            .collect::<Vec<_>>();
        if !self
            .scene
            .compatible_projected_instances(&projected, self.gizmo_mode)
        {
            return Ok(false);
        }
        self.apply_instance_delta(delta)?;
        Ok(true)
    }
}
