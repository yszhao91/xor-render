//! 同帧辅助输出的公共消费入口；共享设备域验证与普通render保持一致。
use crate::{
    canvas::RenderCanvasRequest,
    canvas_wgpu::{
        CanvasRenderError, WgpuCanvasOutputConsumer, WgpuCanvasRenderer, WgpuCanvasTarget,
    },
};

impl WgpuCanvasRenderer {
    /// 在同一宿主encoder内消费按需共享表面。未请求输出时consumer收到空切片。
    /// 只允许同帧采样/复制；编码失败不调用consumer，取消由宿主正常丢弃encoder。
    pub fn render_with_outputs(
        &mut self,
        target: WgpuCanvasTarget<'_>,
        requests: &[RenderCanvasRequest],
        consumer: &mut dyn WgpuCanvasOutputConsumer,
    ) -> Result<(), CanvasRenderError> {
        if self.gpu_context.is_some() {
            return Err(CanvasRenderError::GpuContextRequired);
        }
        let result = self.render_internal(target, requests, Some(consumer));
        self.record_texture_residency_result(&result);
        result
    }

    /// 与render_with_context同设备域；真实后处理/异步拾取借用本次输出，不建第二renderer。
    pub fn render_with_context_and_outputs<'a>(
        &mut self,
        context: &'a std::sync::Arc<xor_gpu::GpuContext>,
        mut target: WgpuCanvasTarget<'a>,
        requests: &[RenderCanvasRequest],
        consumer: &mut dyn WgpuCanvasOutputConsumer,
    ) -> Result<(), CanvasRenderError> {
        if !self
            .gpu_context
            .as_ref()
            .is_some_and(|owner| std::sync::Arc::ptr_eq(owner, context))
        {
            return Err(CanvasRenderError::GpuContextMismatch);
        }
        target.device = context.device();
        target.queue = context.queue();
        let result = self.render_internal(target, requests, Some(consumer));
        self.record_texture_residency_result(&result);
        result
    }
}
