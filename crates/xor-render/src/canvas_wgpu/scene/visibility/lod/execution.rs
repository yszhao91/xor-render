//! 真实顺序Select→局部Count/Scan→多级Scan→Scatter→Args，每阶段独立Compute依赖。
use super::{LodFrameBindings, LodPipelines, LodVisibility};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu::scene) enum LodPhase {
    Select,
    CullScan,
    Scan(u32),
    Scatter,
    Arguments,
}

impl LodVisibility {
    /// 空source不创建额外分派；NoRender由root不遍历任何view，因此不会调用本序列。
    pub(in crate::canvas_wgpu::scene) fn phases(&self) -> &[LodPhase] {
        &self.phases
    }

    /// 调用方逐phase包围真实query并记录work；不会把Select借名计入旧Cull统计。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn encode_phase(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &LodPipelines,
        bindings: &LodFrameBindings,
        view: u32,
        phase: LodPhase,
        dispatch_limit: u32,
    ) {
        self.encode_phase_with_occlusion(
            encoder,
            pipelines,
            bindings,
            view,
            phase,
            dispatch_limit,
            None,
        );
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "原LOD资源和可选HZB读者保持独立域借用"
    )]
    pub(in crate::canvas_wgpu::scene) fn encode_phase_with_occlusion(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &LodPipelines,
        bindings: &LodFrameBindings,
        view: u32,
        phase: LodPhase,
        dispatch_limit: u32,
        query: Option<(
            &super::super::super::occlusion_consumer::OcclusionQueryBinding,
            &super::super::super::occlusion_consumer::OcclusionQueryPrograms,
        )>,
    ) {
        let (pipeline, items, level) = match phase {
            LodPhase::Select => (&pipelines.select, self.layout.source_count, 0),
            LodPhase::CullScan => (
                query
                    .and_then(|(_, p)| p.lod.as_ref())
                    .unwrap_or(&pipelines.cull),
                self.layout.candidate_count,
                0,
            ),
            LodPhase::Scan(level) => (
                &pipelines.scan,
                self.layout.scan.levels[level as usize][1],
                level,
            ),
            LodPhase::Scatter => (&pipelines.scatter, self.layout.candidate_count, 0),
            LodPhase::Arguments => (&pipelines.arguments, self.layout.bin_count, 0),
        };
        let view_offset = (u64::from(view) * self.layout.stride) as u32;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Xor actual per-view GPU LOD phase"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        if phase == LodPhase::Select {
            pass.set_bind_group(0, &bindings.select, &[view_offset]);
        } else {
            pass.set_bind_group(
                0,
                &bindings.count,
                &[view_offset, (u64::from(level) * self.layout.stride) as u32],
            );
        }
        if phase == LodPhase::CullScan {
            if let Some((binding, _)) = query {
                pass.set_bind_group(1, &binding.group, &[]);
            }
        }
        let (x, y) = super::super::execution::dispatch(items, dispatch_limit);
        pass.dispatch_workgroups(x, y, 1);
    }
}

/// 只在目录建立时物化；源数与扫描层级均已通过同一资源计划验证。
pub(super) fn phase_plan(source_count: u32, scan_count: usize) -> Vec<LodPhase> {
    if source_count == 0 {
        return Vec::new();
    }
    let mut phases = Vec::with_capacity(scan_count + 3);
    phases.extend([LodPhase::Select, LodPhase::CullScan]);
    phases.extend((1..scan_count as u32).map(LodPhase::Scan));
    phases.extend([LodPhase::Scatter, LodPhase::Arguments]);
    phases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_source_has_no_phase_even_with_nonempty_scan_description() {
        assert!(phase_plan(0, 0).is_empty());
        assert!(phase_plan(0, 6).is_empty());
    }

    #[test]
    fn directory_phase_order_covers_each_approved_scan_level_once() {
        for count in 1..=super::super::super::scan::MAX_LEVELS {
            let phases = phase_plan(1, count);
            assert_eq!(&phases[..2], &[LodPhase::Select, LodPhase::CullScan]);
            assert_eq!(
                &phases[phases.len() - 2..],
                &[LodPhase::Scatter, LodPhase::Arguments]
            );
            assert_eq!(phases.len(), count + 3);
            assert_eq!(
                phases[2..phases.len() - 2],
                (1..count as u32).map(LodPhase::Scan).collect::<Vec<_>>()
            );
        }
    }
}
