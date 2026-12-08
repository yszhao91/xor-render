//! 两端共享的真实帧提交与相机投影；不持有第二套场景。
use super::{super::scene, *};
impl Demo {
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn draw(
        &mut self,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        self.draw_with(target, width, height, |_| Ok(())).await
    }

    /// 末尾闭包同步追加呈现拷贝；所有异步资源准备结束后才获取浏览器临时画布纹理。
    pub async fn draw_with<T>(
        &mut self,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        finish: impl FnOnce(&mut xor_gpu::GpuFrameEncoder) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut request = self.config.map_or_else(
            || scene::request(width, height),
            |config| config.request(width, height),
        );
        let offset = self.inputs.camera_offset_y();
        if let Some(view) = request.view_camera.as_mut() {
            view.camera.position[1] += offset;
            if let Some(target) = view.camera.target.as_mut() {
                target[1] += offset;
            }
        }
        let requests = [request];
        let candidate = self.encode_frame(target, width, height, &requests).await;
        #[cfg(target_arch = "wasm32")]
        let candidate = match candidate {
            Err(xor_render::canvas_wgpu::CanvasRenderError::UploadFrameLimitExceeded {
                ..
            }) => {
                // 本宿主不保留未提交帧：成功必提交，错误/取消整帧Drop。
                // 只处理真实已提交工作造成的背压；其它错误原样返回，也不扩大8帧额度。
                self.context
                    .wait_for_submitted_work()
                    .await
                    .map_err(|e| e.to_string())?;
                self.queue_waits = self.queue_waits.saturating_add(1);
                self.encode_frame(target, width, height, &requests).await
            }
            other => other,
        };
        let mut frame = candidate.map_err(|error| error.to_string())?;
        let output = finish(&mut frame)?;
        self.context
            .submit_frame(frame.finish())
            .map_err(|error| error.to_string())?;
        Ok(output)
    }

    async fn encode_frame(
        &mut self,
        target: &wgpu::TextureView,
        width: u32,
        height: u32,
        requests: &[xor_render::canvas::RenderCanvasRequest],
    ) -> Result<xor_gpu::GpuFrameEncoder, xor_render::canvas_wgpu::CanvasRenderError> {
        let mut frame = self
            .context
            .create_frame_encoder(Some("Xor public demo frame"));
        self.renderer
            .render_frame_async(
                &mut frame,
                WgpuCanvasAttachments {
                    color_view: target,
                    resolve_target: None,
                    format: self.format,
                    width,
                    height,
                    sample_count: 1,
                },
                requests,
            )
            .await?;
        Ok(frame)
    }
}
