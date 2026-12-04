//! 同宿主encoder消费当前ID；这里只编码复制，绝不提前映射未提交命令。
use super::*;
use crate::canvas_wgpu::{WgpuCanvasOutputConsumer, WgpuCanvasSurfaceOutput};

impl WgpuCanvasOutputConsumer for CanvasObjectPickQueue {
    fn encode(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        outputs: &[WgpuCanvasSurfaceOutput<'_>],
    ) {
        let request = self
            .latest
            .as_ref()
            .or_else(|| self.in_flight.as_ref().map(|flight| &flight.request));
        if let Some(request) = request {
            self.current = outputs
                .iter()
                .find(|output| output.metadata.view_id == request.view.id)
                .map(|output| output.metadata.clone());
        }
        if self.in_flight.is_some() || self.encoded.is_some() {
            return;
        }
        let Some(request) = self.latest.as_ref() else {
            return;
        };
        let Some(output) = outputs
            .iter()
            .find(|output| output.metadata.view_id == request.view.id)
        else {
            return;
        };
        if output.metadata.scene_revision != request.scene_revision {
            self.latest = None;
            return;
        }
        match output.encode_object_id_query(device, encoder, request.pixel) {
            Ok(query) => {
                self.encoded = Some(Encoded {
                    request: self.latest.take().expect("已检查最新请求"),
                    metadata: output.metadata.clone(),
                    query,
                    device: device.clone(),
                })
            }
            Err(error) => {
                // 裁剪外点击不借旧附件；保留请求让宿主显式回退或取消。
                eprintln!("当前对象ID不能编码：{error}");
            }
        }
    }
}
