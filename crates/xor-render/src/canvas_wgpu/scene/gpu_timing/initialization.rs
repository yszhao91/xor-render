//! 有界查询池与三帧回读资源构造；与每帧编码职责分开。
use super::*;
use std::sync::atomic::AtomicU64;
static NEXT_TIMELINE: AtomicU64 = AtomicU64::new(1);

impl GpuFrameTimer {
    pub(in crate::canvas_wgpu::scene) fn new(device: &wgpu::Device) -> Self {
        let domain = NEXT_TIMELINE
            .fetch_update(
                std::sync::atomic::Ordering::Relaxed,
                std::sync::atomic::Ordering::Relaxed,
                |n| n.checked_add(1),
            )
            .unwrap_or(0);
        Self::new_in_timeline(device, domain)
    }

    pub(in crate::canvas_wgpu::scene) fn new_in_timeline(
        device: &wgpu::Device,
        timeline_domain: u64,
    ) -> Self {
        let supported = device.features().contains(
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
        );
        let query_set = supported.then(|| {
            device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Xor production frame/pass timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: QUERY_COUNT,
            })
        });
        let resolve_buffer = supported.then(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Xor production timestamp resolve"),
                size: QUERY_BYTES,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            })
        });
        let readback_slots = if supported {
            (0..READBACK_SLOT_COUNT)
                .map(|_| ReadbackSlot {
                    buffer: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("Xor production timestamp readback"),
                        size: QUERY_BYTES,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    }),
                    mapping: None,
                    frame_index: 0,
                    environment_batch: None,
                    upload_work: None,
                    passes: Vec::new(),
                    kernels: Vec::new(),
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            timeline_domain,
            query_set,
            resolve_buffer,
            readback_slots,
            active_slot: None,
            next_slot: 0,
            timestamp_period_ns: 0.0,
            completed: Vec::new(),
            coverage: GpuTimingCoverage::default(),
            #[cfg(test)]
            environment_stage_timing: true,
        }
    }
}
