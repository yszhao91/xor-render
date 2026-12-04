//! 真正成功的HDR冷帧锁定合作模式，全部后续帧核对同一实际设备策略。
use super::super::arguments::{Arguments, ChangeCase, EnvironmentChoice};
use xor_render::{
    canvas_scene::EnvironmentMode,
    production::{ProductionFrameDiagnostics, ENVIRONMENT_COOK_ALGORITHM_REVISION},
};

pub(crate) struct FrameContract {
    expected_lanes: u32,
    cold_lanes: Option<u32>,
}

impl FrameContract {
    pub(crate) fn new(limits: &wgpu::Limits) -> Self {
        // 仅验收成功HDR；完整Cook能力由实际诊断核对，额外合作阈值来自Device。
        let cooperative = limits.max_compute_workgroup_storage_size >= 1024
            && limits.max_compute_workgroups_per_dimension >= 32;
        Self {
            expected_lanes: if cooperative { 64 } else { 1 },
            cold_lanes: None,
        }
    }

    pub(crate) fn observe(
        &mut self,
        args: &Arguments,
        diagnostics: &ProductionFrameDiagnostics,
        measured: bool,
    ) -> Result<(), String> {
        if args.environment != EnvironmentChoice::Hdr {
            return Ok(());
        }
        let env = &diagnostics.environment;
        if !env.recorded
            || !env.supported_sampling
            || !env.supported_cook
            || env.actual_mode != EnvironmentMode::HdrIbl
            || env.cook_algorithm_revision != Some(ENVIRONMENT_COOK_ALGORITHM_REVISION)
            || env.cook_diffuse_lanes_per_output != Some(self.expected_lanes)
        {
            return Err("HDR冷帧或后续帧的合作模式不符合实际Device能力策略".into());
        }
        match self.cold_lanes {
            None => self.cold_lanes = env.cook_diffuse_lanes_per_output,
            Some(lanes) if env.cook_diffuse_lanes_per_output != Some(lanes) => {
                return Err("HDR合作模式从冷帧到后续帧发生漂移".into());
            }
            Some(_) => {}
        }
        validate_measured(args, diagnostics, measured, self.expected_lanes)
    }
}

/// 只约束明确的HDR稳定病例；资产/完整重装等原有病例保留各自更新语义。
pub(super) fn validate_measured(
    args: &Arguments,
    diagnostics: &ProductionFrameDiagnostics,
    measured: bool,
    expected_lanes: u32,
) -> Result<(), String> {
    if !measured
        || args.environment != EnvironmentChoice::Hdr
        || !matches!(args.case, ChangeCase::Stable)
    {
        return Ok(());
    }
    let env = &diagnostics.environment;
    if !env.recorded
        || !env.supported_sampling
        || !env.supported_cook
        || env.actual_mode != EnvironmentMode::HdrIbl
        || env.cook_algorithm_revision != Some(ENVIRONMENT_COOK_ALGORITHM_REVISION)
        || env.cook_diffuse_lanes_per_output != Some(expected_lanes)
        || !env.ready
        || env.cook_required
        || env.dfg_cook_required
        || env.source_uploaded_bytes != 0
        || env.params_uploaded_bytes != 0
        || env.scalar_updates != 0
        || env.source_updates != 0
        || env.bindings_created != 0
        || env.memory.current_scratch_capacity_bytes != 0
    {
        return Err(
            "HDR正式稳态未满足实际Ready/零Source/零Cook/零参数上传/零新group2/零当前scratch合同"
                .into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_device_thresholds_and_cold_ready_mode_cannot_drift() {
        let args = Arguments {
            environment: EnvironmentChoice::Hdr,
            ..Default::default()
        };
        for (storage, groups, expected) in [(1023, 32, 1), (1024, 31, 1), (1024, 32, 64)] {
            let limits = wgpu::Limits {
                max_compute_workgroup_storage_size: storage,
                max_compute_workgroups_per_dimension: groups,
                ..Default::default()
            };
            let mut contract = FrameContract::new(&limits);
            let mut d = ProductionFrameDiagnostics::default();
            d.environment.recorded = true;
            d.environment.supported_sampling = true;
            d.environment.supported_cook = true;
            d.environment.actual_mode = EnvironmentMode::HdrIbl;
            d.environment.cook_algorithm_revision = Some(ENVIRONMENT_COOK_ALGORITHM_REVISION);
            d.environment.cook_diffuse_lanes_per_output = Some(expected);
            d.environment.cook_required = true;
            assert!(contract.observe(&args, &d, false).is_ok());
            assert!(contract.observe(&args, &d, true).is_err());
            d.environment.cook_required = false;
            d.environment.ready = true;
            assert!(contract.observe(&args, &d, true).is_ok());
            d.environment.cook_diffuse_lanes_per_output = Some(if expected == 1 { 64 } else { 1 });
            assert!(contract.observe(&args, &d, false).is_err());
            assert!(contract.observe(&args, &d, true).is_err());
        }
    }
}
