//! 时间戳回读与严格样本解码；不等待 GPU，不保留可重复消费的旧结果。

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use crate::production::{GpuFrameTiming, GpuPassTiming, ProductionPass};

use super::{GpuFrameTimer, MAP_CANCELLED, MAP_FAILED, MAP_PENDING, MAP_READY};

/// 回调被未提交命令丢弃时释放查询槽；不能永久保留一个不会返回的 Pending。
pub(super) struct MappingGuard(Arc<AtomicU8>);

impl MappingGuard {
    pub(super) fn new(state: Arc<AtomicU8>) -> Self {
        Self(state)
    }
    pub(super) fn complete(self, result: Result<(), wgpu::BufferAsyncError>) {
        self.0.store(
            if result.is_ok() {
                MAP_READY
            } else {
                MAP_FAILED
            },
            Ordering::Release,
        );
    }
}

impl Drop for MappingGuard {
    fn drop(&mut self) {
        let _ = self.0.compare_exchange(
            MAP_PENDING,
            MAP_CANCELLED,
            Ordering::Release,
            Ordering::Relaxed,
        );
    }
}

impl GpuFrameTimer {
    pub(in crate::canvas_wgpu::scene) fn collect_ready_results(&mut self, device: &wgpu::Device) {
        if self.query_set.is_none() {
            return;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        for slot in &mut self.readback_slots {
            let Some(completion) = &slot.mapping else {
                continue;
            };
            match completion.load(Ordering::Acquire) {
                MAP_PENDING => {}
                MAP_READY => {
                    let mapped = slot.buffer.get_mapped_range(..);
                    let mut sample = decode_timestamps(
                        &mapped,
                        slot.frame_index,
                        &slot.passes,
                        &slot.kernels,
                        self.timestamp_period_ns,
                    );
                    if let Some(sample) = &mut sample {
                        sample.environment_batch = slot.environment_batch;
                        sample.upload_work = slot.upload_work.clone();
                        if let Some(span) = &mut sample.timestamp_span {
                            span.timeline_domain = self.timeline_domain;
                        }
                    }
                    drop(mapped);
                    slot.buffer.unmap();
                    slot.mapping = None;
                    if let Some(sample) = sample {
                        self.completed.push(sample);
                    } else {
                        self.coverage.invalid_results += 1;
                    }
                }
                MAP_FAILED => {
                    slot.buffer.unmap();
                    slot.mapping = None;
                    self.coverage.map_failed_frames += 1;
                }
                MAP_CANCELLED => {
                    // 映射从未提交，无需 unmap；只回收槽并报告取消，不发布伪 GPU 时间。
                    slot.mapping = None;
                    self.coverage.cancelled_frames += 1;
                }
                _ => unreachable!("时间戳回读状态仅允许 pending/ready/failed/cancelled"),
            }
        }
        // 环形槽位顺序不是提交顺序，延迟完成的样本保留各自帧号。
        self.completed
            .sort_unstable_by_key(|sample| sample.frame_index);
    }
}

fn decode_timestamps(
    bytes: &[u8],
    frame_index: u64,
    passes: &[ProductionPass],
    kernels: &[super::kernels::KernelRecord],
    period_ns: f32,
) -> Option<GpuFrameTiming> {
    if !period_ns.is_finite() || period_ns <= 0.0 {
        return None;
    }
    let timestamp = |index: usize| -> Option<u64> {
        let offset = index.checked_mul(8)?;
        Some(u64::from_le_bytes(
            bytes.get(offset..offset + 8)?.try_into().ok()?,
        ))
    };
    let begin = timestamp(0)?;
    let end = timestamp(1)?;
    let to_ms = |ticks: u64| ticks as f64 * f64::from(period_ns) / 1_000_000.0;
    let total_ms = to_ms(end.checked_sub(begin)?);
    let mut previous_end = begin;
    let mut samples = Vec::with_capacity(passes.len());
    let mut pass_ranges = Vec::with_capacity(passes.len());
    for (index, pass) in passes.iter().enumerate() {
        let pass_begin = timestamp(2 + index * 2)?;
        let pass_end = timestamp(3 + index * 2)?;
        if pass_begin < previous_end || pass_end > end {
            return None;
        }
        samples.push(GpuPassTiming {
            pass: *pass,
            duration_ms: to_ms(pass_end.checked_sub(pass_begin)?),
        });
        previous_end = pass_end;
        pass_ranges.push((*pass, pass_begin, pass_end));
    }
    Some(GpuFrameTiming {
        frame_index,
        environment_batch: None,
        upload_work: None,
        timestamp_span: Some(crate::production::GpuTimestampSpan {
            timeline_domain: 0,
            begin_ticks: begin,
            end_ticks: end,
            timestamp_period_ns: period_ns,
        }),
        total_ms,
        passes: samples,
        kernels: super::kernels::decode(
            bytes,
            2 + passes.len() * 2,
            kernels,
            period_ns,
            &pass_ranges,
        )?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(ticks: &[u64]) -> Vec<u8> {
        ticks.iter().flat_map(|tick| tick.to_le_bytes()).collect()
    }

    #[test]
    fn delayed_sample_keeps_submission_identity_and_stage_order() {
        let passes = [ProductionPass::HdrForward, ProductionPass::Tonemap];
        let sample = decode_timestamps(
            &bytes(&[100, 900, 120, 500, 550, 850]),
            41,
            &passes,
            &[],
            2_000.0,
        )
        .unwrap();
        assert_eq!(sample.frame_index, 41);
        assert_eq!(sample.total_ms, 1.6);
        assert_eq!(sample.passes[0].duration_ms, 0.76);
        assert_eq!(sample.passes[1].duration_ms, 0.6);
    }

    #[test]
    fn corrupt_or_incomplete_samples_are_rejected_instead_of_reusing_old_time() {
        let passes = [ProductionPass::HdrForward];
        for ticks in [
            &[900, 100, 100, 500][..],
            &[100, 900, 120, 950],
            &[100, 900, 500, 120],
            &[100, 900],
        ] {
            assert!(decode_timestamps(&bytes(ticks), 5, &passes, &[], 1.0).is_none());
        }
        for period in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(
                decode_timestamps(&bytes(&[100, 900, 120, 500]), 5, &passes, &[], period).is_none()
            );
        }
    }

    #[test]
    fn pass_must_be_inside_its_frame_and_not_overlap_previous_stage() {
        let passes = [ProductionPass::HdrForward, ProductionPass::Tonemap];
        assert!(
            decode_timestamps(&bytes(&[100, 900, 90, 500, 550, 850]), 5, &passes, &[], 1.0)
                .is_none()
        );
        assert!(
            decode_timestamps(
                &bytes(&[100, 900, 120, 500, 450, 850]),
                5,
                &passes,
                &[],
                1.0
            )
            .is_none()
        );
    }

    #[test]
    fn cook_without_visibility_and_mixed_parents_decode_in_the_same_frame() {
        use super::super::kernels::KernelRecord;
        use crate::production::GpuKernelPhase;
        let environment = KernelRecord {
            phase: GpuKernelPhase::EnvironmentDiffuse,
            view: 0,
            level: 0,
        };
        let sample = decode_timestamps(
            &bytes(&[100, 900, 120, 800, 160, 750]),
            42,
            &[ProductionPass::EnvironmentCook],
            &[environment],
            1.0,
        )
        .unwrap();
        assert_eq!(sample.frame_index, 42);
        assert_eq!(sample.kernels[0].phase, GpuKernelPhase::EnvironmentDiffuse);
        let records = [
            KernelRecord {
                phase: GpuKernelPhase::EnvironmentDfg,
                view: 0,
                level: 0,
            },
            KernelRecord {
                phase: GpuKernelPhase::CullScan,
                view: 3,
                level: 0,
            },
        ];
        let passes = [
            ProductionPass::EnvironmentCook,
            ProductionPass::GpuVisibility,
        ];
        let valid = [100, 1100, 120, 450, 500, 1050, 130, 400, 550, 1000];
        let mixed = decode_timestamps(&bytes(&valid), 43, &passes, &records, 1.0).unwrap();
        assert_eq!(mixed.kernels.len(), 2);
        assert_eq!(mixed.kernels[1].view_index, 3);
        // 帧整体范围内也不能借用相邻父阶段来接受越界的环境查询。
        let mut wrong_parent = valid;
        wrong_parent[7] = 550;
        assert!(decode_timestamps(&bytes(&wrong_parent), 43, &passes, &records, 1.0).is_none());
    }
}
