use super::{CanvasCaptureError as Error, CanvasFrameCapture};
use crate::{
    canvas::RenderCanvasRequest,
    canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasRenderer},
};
impl CanvasFrameCapture {
    /// 同一已付费离屏目标；供原renderer进行实际Tone/空间AA输出。
    pub fn output_view(&self) -> &wgpu::TextureView {
        &self.owner.view
    }
    pub fn request(&self) -> &super::CanvasCaptureRequest {
        &self.request
    }
    /// 实际分配+CPU紧密数据+写行工作容量，不代表驱动或RSS。
    pub fn logical_bytes(&self) -> u64 {
        self.layout.total_bytes
    }
}
impl WgpuCanvasRenderer {
    /// 复用原tracked渲染入口；请求必须显式含所选AOV，同帧范围不允许隐式裁剪。
    pub fn render_output_capture(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        requests: &[RenderCanvasRequest],
        capture: &mut CanvasFrameCapture,
    ) -> Result<(), Error> {
        if !std::sync::Arc::ptr_eq(frame.context(), &capture.owner.context) {
            return Err(Error::ContextMismatch);
        }
        if capture.registered {
            return Err(Error::Invalid("一次捕获只能编码一个共同帧"));
        }
        let mut matching = requests.iter().filter(|r| r.id == capture.request.view_id);
        let r = matching.next().ok_or(Error::Invalid("捕获视图不存在"))?;
        if matching.next().is_some()
            || r.rect.clipped(
                capture.request.target_extent[0],
                capture.request.target_extent[1],
            ) != Some(capture.request.rect)
        {
            return Err(Error::Invalid("捕获必须匹配唯一实际有效视图区域"));
        }
        let needed = capture.request.channels.auxiliary_outputs();
        if needed.union(r.auxiliary_outputs) != r.auxiliary_outputs {
            return Err(Error::Invalid("请求没有显式开启所选AOV"));
        }
        capture.register(frame)?;
        let view = capture.owner.view.clone();
        let [width, height] = capture.request.target_extent;
        self.render_frame_with_outputs(
            frame,
            WgpuCanvasAttachments {
                color_view: &view,
                resolve_target: None,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                width,
                height,
                sample_count: 1,
            },
            requests,
            capture,
        )
        .map_err(|e| Error::Readback(e.to_string()))?;
        capture.encode_sdr(frame.encoder_mut());
        capture.finish_graph()?;
        Ok(())
    }
}

impl CanvasFrameCapture {
    /// 借真实同帧Capture图检查producer/Copy范围；不复制图或暴露可变权威。
    pub fn with_output_graph<R>(
        &self,
        inspect: impl FnOnce(&crate::production::OutputCaptureGraph) -> R,
    ) -> Option<R> {
        let state = self.owner.encoded.lock().expect("私有捕获图状态");
        state.graph.as_ref().map(inspect)
    }
}

impl WgpuCanvasRenderer {
    /// 有限冷准备帧也保留原目标票据到实际GPU完成；不复制、不标记捕获可读。
    pub fn render_capture_preparation(
        &mut self,
        frame: &mut xor_gpu::GpuFrameEncoder,
        requests: &[RenderCanvasRequest],
        capture: &CanvasFrameCapture,
    ) -> Result<(), Error> {
        if !std::sync::Arc::ptr_eq(frame.context(), &capture.owner.context) {
            return Err(Error::ContextMismatch);
        }
        if capture.registered {
            return Err(Error::Invalid("已编码捕获不能继续改写目标"));
        }
        capture.retain_preparation(frame)?;
        let [width, height] = capture.request.target_extent;
        self.render_frame(
            frame,
            WgpuCanvasAttachments {
                color_view: &capture.owner.view,
                resolve_target: None,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                width,
                height,
                sample_count: 1,
            },
            requests,
        )
        .map_err(|e| Error::Readback(e.to_string()))
    }
}
