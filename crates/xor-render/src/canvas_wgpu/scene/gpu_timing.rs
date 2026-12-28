//! 逐帧/逐阶段的 GPU 时间戳；环形异步回读只发布新完成的带帧号样本。

use crate::production::{GpuFrameTiming, GpuTimingCoverage, GpuTimingStatus, ProductionPass};
use std::sync::{atomic::AtomicU8, Arc};

mod initialization;
mod kernels;
#[cfg(debug_assertions)]
pub(super) mod raster;
mod readback;
mod state;
pub(super) use state::GpuFrameTimer;
use state::ReadbackSlot;
#[cfg(test)]
mod test_control;

const MAX_TIMED_PASSES: usize = 32;
const MAX_TIMED_KERNELS: usize = 256;
const QUERY_COUNT: u32 = 2 + 2 * (MAX_TIMED_PASSES + MAX_TIMED_KERNELS) as u32;
const QUERY_BYTES: u64 = QUERY_COUNT as u64 * 8;
const READBACK_SLOT_COUNT: usize = 3;
const MAP_PENDING: u8 = 0;
const MAP_READY: u8 = 1;
const MAP_FAILED: u8 = 2;
const MAP_CANCELLED: u8 = 3;

impl GpuFrameTimer {
    #[cfg(debug_assertions)]
    pub(super) fn period_ns(&self) -> f32 {
        self.timestamp_period_ns
    }
    pub(super) fn timeline_domain(&self) -> u64 {
        self.timeline_domain
    }
    pub(super) fn begin_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame_index: u64,
        passes: &[ProductionPass],
    ) {
        self.completed.clear();
        self.active_slot = None;
        if !self.is_supported() {
            return;
        }
        self.coverage.attempted_frames += 1;
        self.timestamp_period_ns = queue.get_timestamp_period();
        self.collect_ready_results(device);
        if passes.len() > MAX_TIMED_PASSES {
            self.coverage.invalid_results += 1;
            return;
        }
        let Some(index) = self.acquire_idle_slot() else {
            self.coverage.slot_exhausted_frames += 1;
            return;
        };
        let slot = &mut self.readback_slots[index];
        slot.frame_index = frame_index;
        slot.passes.clear();
        slot.passes.extend_from_slice(passes);
        slot.kernels.clear();
        slot.environment_batch = None;
        slot.upload_work = None;
        self.active_slot = Some(index);
        encoder.write_timestamp(self.query_set.as_ref().unwrap(), 0);
    }

    /// 只有本帧真实Cook才附带批次身份；不改变查询成功/完成事实。
    pub(super) fn set_environment_batch(
        &mut self,
        context: Option<crate::production::EnvironmentBatchTiming>,
    ) {
        if let Some(index) = self.active_slot {
            debug_assert!(
                context.is_none()
                    || self.readback_slots[index]
                        .passes
                        .contains(&ProductionPass::EnvironmentCook)
            );
            self.readback_slots[index].environment_batch = context;
        }
    }

    /// 上传查询复用同样的有限回读槽，元数据与真正查询槽共同存活。
    pub(super) fn set_upload_work(&mut self, work: crate::production::GpuUploadWork) {
        if let Some(index) = self.active_slot {
            self.readback_slots[index].upload_work = Some(work);
        }
    }

    pub(super) fn begin_pass(&self, encoder: &mut wgpu::CommandEncoder, pass_index: usize) {
        if self.active_slot.is_some() {
            encoder.write_timestamp(self.query_set.as_ref().unwrap(), 2 + pass_index as u32 * 2);
        }
    }

    pub(super) fn end_pass(&self, encoder: &mut wgpu::CommandEncoder, pass_index: usize) {
        if self.active_slot.is_some() {
            encoder.write_timestamp(self.query_set.as_ref().unwrap(), 3 + pass_index as u32 * 2);
        }
    }

    pub(super) fn end_frame(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(index) = self.active_slot.take() else {
            return;
        };
        let query_set = self.query_set.as_ref().unwrap();
        let resolve = self.resolve_buffer.as_ref().unwrap();
        let slot = &mut self.readback_slots[index];
        let query_count = 2 + (slot.passes.len() + slot.kernels.len()) as u32 * 2;
        encoder.write_timestamp(query_set, 1);
        encoder.resolve_query_set(query_set, 0..query_count, resolve, 0);
        encoder.copy_buffer_to_buffer(resolve, 0, &slot.buffer, 0, query_count as u64 * 8);
        let completion = Arc::new(AtomicU8::new(MAP_PENDING));
        let callback_completion = readback::MappingGuard::new(Arc::clone(&completion));
        encoder.map_buffer_on_submit(&slot.buffer, wgpu::MapMode::Read, .., move |result| {
            callback_completion.complete(result);
        });
        slot.mapping = Some(completion);
        self.coverage.scheduled_frames += 1;
        self.next_slot = (index + 1) % self.readback_slots.len();
    }

    pub(super) fn is_supported(&self) -> bool {
        self.query_set.is_some()
    }

    pub(super) fn status(&self) -> GpuTimingStatus {
        if !self.is_supported() {
            GpuTimingStatus::Unavailable
        } else if let Some(sample) = self.completed.last() {
            GpuTimingStatus::Available(sample.total_ms as f32)
        } else {
            GpuTimingStatus::Pending
        }
    }

    pub(super) fn take_samples(&mut self) -> Vec<GpuFrameTiming> {
        std::mem::take(&mut self.completed)
    }
    pub(super) fn coverage(&self) -> GpuTimingCoverage {
        self.coverage
    }

    fn acquire_idle_slot(&self) -> Option<usize> {
        (0..self.readback_slots.len())
            .map(|offset| (self.next_slot + offset) % self.readback_slots.len())
            .find(|&index| self.readback_slots[index].mapping.is_none())
    }
}

#[cfg(test)]
mod dfg_sentinel_raw;
#[cfg(test)]
pub(in crate::canvas_wgpu::scene) use dfg_sentinel_raw::GpuRawQueryObservation;
