//! 仅测试的已映射原query观察；必须在正式collect解码/unmap前读取。
use super::{GpuFrameTimer, MAP_READY};
use crate::production::{GpuKernelPhase, ProductionPass};
use std::sync::atomic::Ordering;

#[derive(Clone, Debug, serde::Serialize)]
pub(in crate::canvas_wgpu::scene) struct GpuRawQueryObservation {
    pub slot_index: usize,
    pub frame_index: u64,
    pub timeline_domain: u64,
    pub timestamp_period_ns: f32,
    pub map_state: u8,
    pub query_count: usize,
    pub query_bytes: Vec<u8>,
    pub frame_query_indices: [usize; 2],
    pub pass_ranges: Vec<RawPassRange>,
    pub kernel_ranges: Vec<RawKernelRange>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub(in crate::canvas_wgpu::scene) struct RawPassRange {
    pub pass: ProductionPass,
    pub query_indices: [usize; 2],
}

#[derive(Clone, Debug, serde::Serialize)]
pub(in crate::canvas_wgpu::scene) struct RawKernelRange {
    pub phase: GpuKernelPhase,
    pub view_index: u32,
    pub scan_level: u32,
    pub query_indices: [usize; 2],
}

impl GpuFrameTimer {
    /// 只克隆实际MAP_READY槽的原始CPU映射，不增加query/poll/unmap/新时序域。
    pub(in crate::canvas_wgpu::scene) fn test_ready_raw_query_slots(
        &self,
    ) -> Vec<GpuRawQueryObservation> {
        let mut observations = Vec::new();
        for (slot_index, slot) in self.readback_slots.iter().enumerate() {
            let Some(mapping) = &slot.mapping else {
                continue;
            };
            let map_state = mapping.load(Ordering::Acquire);
            if map_state != MAP_READY {
                continue;
            }
            let query_count = 2 + 2 * (slot.passes.len() + slot.kernels.len());
            let mapped = slot.buffer.get_mapped_range(..);
            let query_bytes = mapped[..query_count * 8].to_vec();
            drop(mapped);
            let pass_ranges = slot
                .passes
                .iter()
                .enumerate()
                .map(|(index, pass)| RawPassRange {
                    pass: *pass,
                    query_indices: [2 + 2 * index, 3 + 2 * index],
                })
                .collect();
            let kernel_start = 2 + 2 * slot.passes.len();
            let kernel_ranges = slot
                .kernels
                .iter()
                .enumerate()
                .map(|(index, record)| RawKernelRange {
                    phase: record.phase,
                    view_index: record.view,
                    scan_level: record.level,
                    query_indices: [kernel_start + 2 * index, kernel_start + 2 * index + 1],
                })
                .collect();
            observations.push(GpuRawQueryObservation {
                slot_index,
                frame_index: slot.frame_index,
                timeline_domain: self.timeline_domain,
                timestamp_period_ns: self.timestamp_period_ns,
                map_state,
                query_count,
                query_bytes,
                frame_query_indices: [0, 1],
                pass_ranges,
                kernel_ranges,
            });
        }
        observations
    }
}
