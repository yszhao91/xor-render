//! 原子性测试的资源编码入口；仅测试负责提交独立编码器。

use super::*;
use crate::canvas_scene::CanvasGizmoMode;
use crate::canvas_wgpu::{uploads::FrameUploadPool, CanvasRenderError};

impl super::super::SceneRenderer {
    pub(super) fn test_update_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &CanvasSceneSnapshot,
        gizmo: CanvasGizmoMode,
    ) -> Result<(), CanvasRenderError> {
        let mut pool = FrameUploadPool::new(device, 512 * 1024 * 1024, 8);
        let mut uploads = pool.begin(device)?;
        let mut encoder = device.create_command_encoder(&Default::default());
        let result = self.encode_scene_resources(device, &mut encoder, &mut uploads, scene, gizmo);
        uploads.finish(&mut encoder);
        queue.submit([encoder.finish()]);
        result
    }
}
