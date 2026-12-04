//! 有界 kernel 查询复用帧槽；超额不阻塞、不覆盖在途查询。
use super::{GpuFrameTimer, MAX_TIMED_KERNELS};
use crate::production::{GpuKernelPhase, GpuKernelTiming, ProductionPass};

pub(super) struct KernelRecord {
    pub(super) phase: GpuKernelPhase,
    pub(super) view: u32,
    pub(super) level: u32,
}

/// 核验真实阶段顺序及父阶段范围，拒绝未写/缺失/逆序查询。
pub(super) fn decode(
    bytes: &[u8],
    start: usize,
    records: &[KernelRecord],
    period_ns: f32,
    ranges: &[(ProductionPass, u64, u64)],
) -> Option<Vec<GpuKernelTiming>> {
    if records.is_empty() {
        return Some(Vec::new());
    }
    let mut previous = None;
    let tick = |index: usize| -> Option<u64> {
        let offset = index.checked_mul(8)?;
        Some(u64::from_le_bytes(
            bytes.get(offset..offset + 8)?.try_into().ok()?,
        ))
    };
    let mut samples = Vec::with_capacity(records.len());
    for (index, record) in records.iter().enumerate() {
        let (_, parent_begin, parent_end) = ranges
            .iter()
            .find(|(pass, _, _)| *pass == record.phase.parent_pass())?;
        let begin = tick(start + index * 2)?;
        let finish = tick(start + index * 2 + 1)?;
        if begin < *parent_begin || finish > *parent_end || previous.is_some_and(|end| begin < end)
        {
            return None;
        }
        samples.push(GpuKernelTiming {
            phase: record.phase,
            view_index: record.view,
            scan_level: record.level,
            duration_ms: finish.checked_sub(begin)? as f64 * f64::from(period_ns) / 1_000_000.0,
        });
        previous = Some(finish);
    }
    Some(samples)
}

impl GpuFrameTimer {
    pub(in crate::canvas_wgpu::scene) fn begin_kernel(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        phase: GpuKernelPhase,
        view: u32,
        level: u32,
    ) -> Option<u32> {
        let query = self.reserve_kernel(phase, view, level)?;
        encoder.write_timestamp(self.query_set.as_ref().unwrap(), query);
        Some(query)
    }

    /// 只登记有界查询；环境阶段由真实首/末 ComputePass 写入两端。
    pub(in crate::canvas_wgpu::scene) fn reserve_kernel(
        &mut self,
        phase: GpuKernelPhase,
        view: u32,
        level: u32,
    ) -> Option<u32> {
        // 仅测试的预先选择：主动关闭的ENV仪表不伪报查询遗漏或产品降级。
        #[cfg(test)]
        if !self.environment_stage_timing && phase.parent_pass() == ProductionPass::EnvironmentCook
        {
            return None;
        }
        let slot = &mut self.readback_slots[self.active_slot?];
        if slot.kernels.len() >= MAX_TIMED_KERNELS {
            self.coverage.omitted_kernels += 1;
            return None;
        }
        let query = 2 + (slot.passes.len() + slot.kernels.len()) as u32 * 2;
        slot.kernels.push(KernelRecord { phase, view, level });
        Some(query)
    }

    /// 借用原 QuerySet，按阶段真实首/末 recipe 设置 Pass 边界，不重复创建查询池。
    pub(in crate::canvas_wgpu::scene) fn compute_pass_timestamps(
        &self,
        query: Option<u32>,
        first: bool,
        last: bool,
    ) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let query = query?;
        if !first && !last {
            return None;
        }
        Some(wgpu::ComputePassTimestampWrites {
            query_set: self.query_set.as_ref()?,
            beginning_of_pass_write_index: first.then_some(query),
            end_of_pass_write_index: last.then_some(query + 1),
        })
    }

    pub(in crate::canvas_wgpu::scene) fn end_kernel(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        query: Option<u32>,
    ) {
        if let Some(query) = query {
            encoder.write_timestamp(self.query_set.as_ref().unwrap(), query + 1);
        }
    }
}

#[cfg(test)]
mod lod_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_queries_keep_view_level_and_parent_range() {
        let records = [
            KernelRecord {
                phase: GpuKernelPhase::CullScan,
                view: 3,
                level: 0,
            },
            KernelRecord {
                phase: GpuKernelPhase::ScanLevels,
                view: 3,
                level: 2,
            },
        ];
        let bytes = |ticks: &[u64]| {
            ticks
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>()
        };
        let sample = decode(
            &bytes(&[120, 300, 320, 400]),
            0,
            &records,
            2_000.0,
            &[(ProductionPass::GpuVisibility, 100, 500)],
        )
        .unwrap();
        assert_eq!(sample[0].view_index, 3);
        assert_eq!(sample[0].duration_ms, 0.36);
        assert_eq!(sample[1].phase, GpuKernelPhase::ScanLevels);
        assert_eq!(sample[1].scan_level, 2);
        for ticks in [
            &[90, 300, 320, 400][..],
            &[120, 300, 290, 400],
            &[120, 300, 320, 550],
            &[120, 300, 400, 320],
            &[120, 300],
        ] {
            assert!(
                decode(
                    &bytes(ticks),
                    0,
                    &records,
                    1.0,
                    &[(ProductionPass::GpuVisibility, 100, 500)]
                )
                .is_none()
            );
        }
        assert!(decode(&bytes(&[120, 300, 320, 400]), 0, &records, 1.0, &[]).is_none());
    }

    #[test]
    fn environment_queries_use_their_own_parent_without_visibility() {
        let records = [KernelRecord {
            phase: GpuKernelPhase::EnvironmentDiffuse,
            view: 0,
            level: 0,
        }];
        let bytes = [120u64, 300]
            .into_iter()
            .flat_map(u64::to_le_bytes)
            .collect::<Vec<_>>();
        let ranges = [(ProductionPass::EnvironmentCook, 100, 500)];
        assert!(decode(&bytes, 0, &records, 1.0, &ranges).is_some());
        assert!(
            decode(
                &bytes,
                0,
                &records,
                1.0,
                &[(ProductionPass::GpuVisibility, 100, 500)]
            )
            .is_none()
        );
        assert!(
            decode(
                &bytes,
                0,
                &records,
                1.0,
                &[(ProductionPass::EnvironmentCook, 125, 500)]
            )
            .is_none()
        );
    }

    #[test]
    fn mixed_kernel_records_preserve_global_order_and_parent_boundaries() {
        let records = [
            KernelRecord {
                phase: GpuKernelPhase::EnvironmentDfg,
                view: 0,
                level: 0,
            },
            KernelRecord {
                phase: GpuKernelPhase::CullScan,
                view: 2,
                level: 0,
            },
        ];
        let ranges = [
            (ProductionPass::EnvironmentCook, 100, 400),
            (ProductionPass::GpuVisibility, 500, 800),
        ];
        let bytes = |ticks: &[u64]| {
            ticks
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>()
        };
        assert!(decode(&bytes(&[120, 350, 520, 700]), 0, &records, 1.0, &ranges).is_some());
        for ticks in [
            [120, 450, 520, 700],
            [520, 700, 120, 350],
            [120, 350, 450, 700],
        ] {
            assert!(decode(&bytes(&ticks), 0, &records, 1.0, &ranges).is_none());
        }
    }
}
