//! 仅验收入口使用的整个 renderer 编码范围 GPU 时间；显式等待不进入生产路径。

use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};

pub(super) struct GpuSpan {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    ready: Arc<AtomicU8>,
}

impl GpuSpan {
    pub(super) fn begin(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) -> Self {
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("baseline complete encoded renderer span"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        let value = Self {
            queries,
            resolve: buffer(
                "baseline span resolve",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            readback: buffer(
                "baseline span readback",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
            ready: Arc::new(AtomicU8::new(3)),
        };
        value.restart(encoder).expect("新查询槽必须可用");
        value
    }

    /// 仅已消费且已unmap的槽可复用；基准每帧等待完成，不重建查询/缓冲污染CPU样本。
    pub(super) fn restart(&self, encoder: &mut wgpu::CommandEncoder) -> Result<(), String> {
        self.ready
            .compare_exchange(3, 0, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "GPU跨度仍在途或未消费，不能复用")?;
        encoder.write_timestamp(&self.queries, 0);
        Ok(())
    }

    pub(super) fn finish(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.queries, 1);
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, 16);
        let ready = self.ready.clone();
        encoder.map_buffer_on_submit(&self.readback, wgpu::MapMode::Read, .., move |result| {
            ready.store(if result.is_ok() { 1 } else { 2 }, Ordering::Release);
        });
    }

    pub(super) fn duration_ms(&self, period_ns: f32) -> Result<f64, String> {
        if self.ready.load(Ordering::Acquire) != 1 || !period_ns.is_finite() || period_ns <= 0.0 {
            return Err("完整编码范围 GPU 查询尚未完成或无效".into());
        }
        let mapped = self.readback.get_mapped_range(..);
        let begin = u64::from_le_bytes(mapped[..8].try_into().unwrap());
        let end = u64::from_le_bytes(mapped[8..16].try_into().unwrap());
        drop(mapped);
        self.readback.unmap();
        self.ready.store(3, Ordering::Release);
        let ticks = end.checked_sub(begin).ok_or("完整编码范围时间戳次序无效")?;
        Ok(ticks as f64 * f64::from(period_ns) / 1_000_000.0)
    }
}
