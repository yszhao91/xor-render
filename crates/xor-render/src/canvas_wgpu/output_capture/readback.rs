//! map回调只完成有界行拷贝并通知；不提交Queue、不等待GPU、不执行文件IO。
use super::{CanvasCaptureError as Error, CanvasCapturedFrame, CanvasFrameCapture};
use std::sync::atomic::Ordering;
impl CanvasFrameCapture {
    /// 仅原共同帧成功提交后启动一次异步读回。宿主照常poll；回调应转发给冷写文件worker。
    /// 取消ticket返回NotSubmitted，不发布零填充数据。
    pub fn read_async(
        self,
        completion: impl FnOnce(Result<CanvasCapturedFrame, Error>) + wgpu::WasmNotSend + 'static,
    ) {
        if self.owner.submitted.load(Ordering::Acquire) == 0 {
            completion(Err(Error::NotSubmitted));
            return;
        }
        let buffer = self.owner.buffer.clone();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if let Err(error) = result {
                    completion(Err(Error::Readback(error.to_string())));
                    return;
                }
                let mapped = self.owner.buffer.slice(..).get_mapped_range();
                let mut pixels = self.pixels;
                for (index, plane) in self
                    .layout
                    .planes
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| p.map(|p| (i, p)))
                {
                    let gpu_tight = self.request.rect.width as usize * plane.bpp as usize;
                    let cpu_tight = self.request.rect.width as usize * plane.cpu_bpp as usize;
                    for y in 0..self.request.rect.height as usize {
                        let src = plane.gpu_offset as usize + y * plane.padded_row as usize;
                        let dst = plane.cpu_offset + y * cpu_tight;
                        let row = &mut pixels[dst..dst + cpu_tight];
                        if index == 1 {
                            decode_hdr_row(&mapped[src..src + gpu_tight], row);
                        } else {
                            row.copy_from_slice(&mapped[src..src + gpu_tight]);
                        }
                    }
                }
                drop(mapped);
                self.owner.buffer.unmap();
                completion(Ok(CanvasCapturedFrame {
                    owner: self.owner,
                    request: self.request,
                    layout: self.layout,
                    pixels,
                    work: self.work,
                }));
            });
    }
}
impl CanvasCapturedFrame {
    /// SDR RGBA8；HDR为物理线性FLOAT RGBA（RGB反乘64一次，A不缩放）；法线HALF、Depth FLOAT、ID UINT。缺通道为None。
    pub fn channel_bytes(&self, channel: super::CanvasCaptureChannels) -> Option<&[u8]> {
        let selected = channel.selected();
        if selected.into_iter().filter(|v| *v).count() != 1 {
            return None;
        }
        let i = selected.into_iter().position(|v| v)?;
        let p = self.layout.planes[i]?;
        let size = self.request.rect.width as usize
            * self.request.rect.height as usize
            * p.cpu_bpp as usize;
        Some(&self.pixels[p.cpu_offset..p.cpu_offset + size])
    }
    pub fn submission_sequence(&self) -> u64 {
        self.owner.submitted.load(Ordering::Acquire)
    }
}

/// GPU HALF RGB用1/64存储单位；FLOAT输出避免物理值超过65504时下转溢出。
/// 乘二的幂不引入额外尾数舍入，Alpha沿原覆盖值且不乘64。
pub(super) fn decode_hdr_row(source: &[u8], target: &mut [u8]) {
    for (s, d) in source
        .as_chunks::<8>()
        .0
        .iter()
        .zip(target.as_chunks_mut::<16>().0)
    {
        for lane in 0..4 {
            let value =
                half::f16::from_bits(u16::from_le_bytes([s[lane * 2], s[lane * 2 + 1]])).to_f32();
            let physical = if lane < 3 { value * 64.0 } else { value };
            d[lane * 4..lane * 4 + 4].copy_from_slice(&physical.to_le_bytes());
        }
    }
}
