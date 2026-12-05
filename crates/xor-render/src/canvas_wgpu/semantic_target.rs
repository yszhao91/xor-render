//! Canvas 稳定对象引用到真实可点击屏幕位置的投影入口。

use super::WgpuCanvasRenderer;

impl WgpuCanvasRenderer {
    /// 返回对象当前视图下的可点击归一化位置，供自动化与无障碍操作复用。
    pub fn project_interaction_target(
        &self,
        object_id: &str,
        aspect_ratio: f32,
    ) -> Option<[f32; 2]> {
        super::interaction::semantic_target_position(
            self.camera,
            &self.scene_snapshot,
            object_id,
            aspect_ratio,
        )
    }
}
