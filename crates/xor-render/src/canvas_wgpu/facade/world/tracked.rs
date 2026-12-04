//! 世界作者视图与同Context共同提交封套接线；局部化只使用当前唯一坐标框架。
use crate::{
    canvas::RenderCanvasRequest,
    canvas_wgpu::{
        CanvasRenderError, WgpuCanvasAttachments, WgpuCanvasOutputConsumer, WgpuCanvasRenderer,
    },
};
use xor_gpu::GpuFrameEncoder;

impl WgpuCanvasRenderer {
    /// f64视图全部预检后编码同一共同帧；只有真实submit回执能晋升姿态和颜色历史。
    pub fn render_world_frame(
        &mut self,
        frame: &mut GpuFrameEncoder,
        attachments: WgpuCanvasAttachments<'_>,
        requests: &[RenderCanvasRequest<f64>],
    ) -> Result<(), CanvasRenderError> {
        let local = self.localize_tracked_world_views(requests)?;
        self.render_frame(frame, attachments, &local)
    }

    /// 输出和历史冻结当前world框架；辅助消费者仍编码到原共同encoder。
    pub fn render_world_frame_with_outputs(
        &mut self,
        frame: &mut GpuFrameEncoder,
        attachments: WgpuCanvasAttachments<'_>,
        requests: &[RenderCanvasRequest<f64>],
        consumer: &mut dyn WgpuCanvasOutputConsumer,
    ) -> Result<(), CanvasRenderError> {
        let local = self.localize_tracked_world_views(requests)?;
        self.render_frame_with_outputs(frame, attachments, &local, consumer)
    }

    fn localize_tracked_world_views(
        &self,
        requests: &[RenderCanvasRequest<f64>],
    ) -> Result<Vec<RenderCanvasRequest>, CanvasRenderError> {
        self.world_frame
            .localize_requests(requests)
            .map_err(|error| CanvasRenderError::InvalidWorldCoordinates {
                reason: error.to_string(),
            })
    }
}
