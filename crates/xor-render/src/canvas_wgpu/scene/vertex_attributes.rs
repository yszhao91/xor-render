//! 属性降级只绑定原实例流；几何页切换始终只影响VB0/IB。
use super::SceneRenderer;
use crate::canvas_wgpu::uploads::FrameUploads;

impl SceneRenderer {
    pub(super) fn bind_instance_attributes(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        uploads: &mut FrameUploads<'_>,
    ) {
        if let Some(buffer) = self.instance_buffers.attribute_buffer() {
            uploads.retain_frame_resource(
                self.instance_buffers
                    .attribute_lease()
                    .expect("属性Buffer已收费")
                    .clone(),
            );
            pass.set_vertex_buffer(1, buffer.slice(..));
        }
    }
}
