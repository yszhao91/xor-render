//! 仅移交原indexed求值器借用的姿态；renderer不接时间、clip或源路径。
use crate::{
    canvas_scene::CanvasAnimationPoseUpdate,
    canvas_wgpu::{CanvasRenderError, WgpuCanvasRenderer},
};
impl WgpuCanvasRenderer {
    /// 全批纯预检后标记原k实例dirty；失败不发布半palette，实际GPU工作仍归统一帧。
    pub fn apply_animation_pose_updates(
        &mut self,
        updates: &[CanvasAnimationPoseUpdate<'_>],
    ) -> Result<(), CanvasRenderError> {
        let indices = self.scene.accept_animation_poses(
            &self.scene_snapshot,
            &self.asset_snapshot,
            &self.object_indices,
            updates,
        )?;
        self.pending_instances.extend(indices);
        Ok(())
    }
}
