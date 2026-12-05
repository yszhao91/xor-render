//! 有限内置程序的实际PSO容量准入；检查发生在任何候选创建前。
use super::SceneProgramDemand;
mod direct;
mod required;
use crate::{canvas_wgpu::CanvasRenderError, production::SceneProgramDiagnostics};
pub(super) use direct::DirectReceipt;
pub(super) use required::RequiredReceipt;

/// 配置/设备/入口专门化在renderer构造后冻结；对象与材质不进入变体键。
#[derive(Clone, Copy, Default)]
pub(super) struct Families(u8, u32);

impl Families {
    pub(super) fn new(demand: SceneProgramDemand) -> Self {
        Self(
            u8::from(demand.transparent)
                | (u8::from(demand.lod) << 1)
                | (u8::from(demand.occlusion) << 2)
                | (u8::from(demand.casters) << 3)
                | (u8::from(demand.count) << 4)
                | (u8::from(!demand.auxiliary_outputs.is_empty()) << 5)
                | (u8::from(demand.temporal_capture) << 6)
                | (u8::from(demand.temporal_aa) << 7),
            u32::from(demand.moon)
                + u32::from(demand.terrain) * 3
                + demand.occlusion_queries
                + u32::from(demand.skinning)
                + if demand.light_directory {
                    super::super::light_clusters::directory::PIPELINE_COUNT
                } else {
                    0
                },
        )
    }

    /// 表面输出按实际已创建mask/入口计数，不把首个需求当全变体预热。
    pub(super) fn with_surface_pipelines(mut self, pipelines: u32) -> Self {
        self.1 += pipelines;
        self
    }
    /// 两个时域程序族按stage真实PSO数收费，包含实际Visible和MSAA专门化。
    pub(super) fn with_temporal_pipelines(mut self, pipelines: u32) -> Self {
        self.1 += pipelines;
        self
    }

    pub(super) fn with_coating_pipelines(mut self, pipelines: u32) -> Self {
        self.1 += pipelines;
        self
    }

    /// 实际工厂成本：透明4（legacy8）、LOD5、HZB9、caster10、Count3、动态Surface及capture1。
    pub(super) fn pipelines(self, legacy: bool) -> u32 {
        let costs = [if legacy { 8 } else { 4 }, 5, 9, 10, 3, 0, 1];
        self.1
            + costs
                .into_iter()
                .enumerate()
                .map(
                    |(bit, cost)| {
                        if self.0 & (1 << bit) == 0 {
                            0
                        } else {
                            cost
                        }
                    },
                )
                .sum::<u32>()
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct CreationReceipt {
    pub(super) pipelines: u32,
    pub(super) cpu_ns: u64,
}

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct ProgramBudget {
    attempts: u64,
    cpu_ns: u64,
    rejections: u64,
    failures: u64,
    required_attempts: u64,
    required_cpu_ns: u64,
    required_failures: u64,
    direct_attempts: u64,
    direct_cpu_ns: u64,
    direct_failures: u64,
}

impl ProgramBudget {
    /// 可选优化的纯门禁；不记拒绝、不创建程序，必须程序仍走正式admit。
    pub(super) fn fits(prepared: Families, requested: Families, legacy: bool, limit: u32) -> bool {
        prepared
            .pipelines(legacy)
            .checked_add(requested.pipelines(legacy))
            .is_some_and(|n| n <= limit)
    }

    pub(super) fn admit(
        &mut self,
        prepared: Families,
        requested: Families,
        legacy: bool,
        limit: u32,
    ) -> Result<CreationReceipt, CanvasRenderError> {
        let prepared_pipelines = prepared.pipelines(legacy);
        let requested_pipelines = requested.pipelines(legacy);
        self.admit_counts(prepared_pipelines, requested_pipelines, limit)
    }

    /// 共用数值准入；固定族与作者Compute不复制另一套容量算术。
    pub(super) fn admit_counts(
        &mut self,
        prepared_pipelines: u32,
        requested_pipelines: u32,
        limit: u32,
    ) -> Result<CreationReceipt, CanvasRenderError> {
        if prepared_pipelines
            .checked_add(requested_pipelines)
            .is_none_or(|n| n > limit)
        {
            self.rejections = self.rejections.saturating_add(1);
            return Err(CanvasRenderError::SceneProgramBudgetExceeded {
                prepared_pipelines,
                requested_pipelines,
                max_pipelines: limit,
            });
        }
        Ok(CreationReceipt {
            pipelines: requested_pipelines,
            cpu_ns: 0,
        })
    }

    pub(super) fn observe(&mut self, elapsed_ns: u64, failed: bool) {
        self.attempts = self.attempts.saturating_add(1);
        self.cpu_ns = self.cpu_ns.saturating_add(elapsed_ns);
        self.failures = self.failures.saturating_add(u64::from(failed));
    }

    pub(super) fn snapshot(
        &self,
        prepared: Families,
        legacy: bool,
        limit: u32,
        receipt: CreationReceipt,
    ) -> SceneProgramDiagnostics {
        SceneProgramDiagnostics {
            recorded: true,
            prepared_pipelines: prepared.pipelines(legacy),
            pipeline_limit: limit,
            prepared_family_mask: prepared.0,
            frame_created_pipelines: receipt.pipelines,
            frame_preparation_cpu_ns: receipt.cpu_ns,
            creation_attempts: self.attempts,
            total_preparation_cpu_ns: self.cpu_ns,
            budget_rejections: self.rejections,
            compilation_failures: self.failures,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_raw_count_gate_never_wraps_when_compute_requests_one_more() {
        let mut budget = ProgramBudget::default();
        assert_eq!(
            budget
                .admit_counts(u32::MAX - 1, 1, u32::MAX)
                .unwrap()
                .pipelines,
            1
        );
        assert!(budget.admit_counts(u32::MAX, 1, u32::MAX).is_err());
        assert_eq!(budget.rejections, 1);
    }
    #[test]
    fn exact_finite_budget_rejects_before_creation_and_preserves_zero() {
        let all = Families::new(SceneProgramDemand {
            authored_lines: false,
            visual_feedback: false,
            required_visible_surface: false,
            wind: Default::default(),
            screen_ao: false,
            particles: false,
            moon: false,
            precipitation: false,
            local_shadows: false,
            directional_shadows: false,
            sheen: false,
            reflection_probe_cook: false,
            main_layers: Default::default(),
            skinning: false,
            dynamic_surface: false,
            coating: false,
            glass: Default::default(),
            glass_background: false,
            specular: Default::default(),
            light_directory: false,
            coating_blend: false,
            temporal_capture: false,
            temporal_aa: false,
            transparent: true,
            lod: true,
            terrain: false,
            occlusion: true,
            occlusion_queries: 0,
            casters: true,
            count: true,
            auxiliary_outputs: Default::default(),
        });
        assert_eq!(all.pipelines(false), 31);
        assert_eq!(all.pipelines(true), 35);
        let mut budget = ProgramBudget::default();
        assert!(budget.admit(Families::default(), all, false, 30).is_err());
        assert_eq!(budget.attempts, 0);
        assert_eq!(budget.rejections, 1);
        assert_eq!(
            budget
                .admit(Families::default(), all, false, 31)
                .unwrap()
                .pipelines,
            31
        );
        assert!(budget.admit(Families::default(), all, true, 31).is_err());
        assert!(budget.admit(Families::default(), all, false, 0).is_err());
        assert_eq!(
            budget
                .admit(Families::default(), Families::default(), false, 0)
                .unwrap()
                .pipelines,
            0
        );
        // 必须族保持原限额；内部目录四PSO只在还有完整余量时开启。
        let optional = Families::new(SceneProgramDemand {
            light_directory: true,
            ..Default::default()
        });
        assert_eq!(optional.pipelines(false), 4);
        assert!(!ProgramBudget::fits(all, optional, false, 34));
        assert!(ProgramBudget::fits(all, optional, false, 35));
        assert!(ProgramBudget::fits(all, Families::default(), false, 31));
        budget.observe(123, true);
        let stable = budget.snapshot(all, false, 64, CreationReceipt::default());
        assert_eq!(stable.frame_created_pipelines, 0);
        assert_eq!(stable.frame_preparation_cpu_ns, 0);
        assert_eq!(stable.creation_attempts, 1);
        assert_eq!(stable.compilation_failures, 1);
    }
}

#[cfg(test)]
#[path = "budget/required_contract_tests.rs"]
mod required_contract_tests;
