//! 按编码帧的实际Cook快照核验阶段集合，防止漏登记查询却宣称覆盖完整。
use xor_render::production::{GpuFrameTiming, GpuKernelPhase, ProductionPass};

const PHASES: [GpuKernelPhase; 6] = [
    GpuKernelPhase::EnvironmentConvert,
    GpuKernelPhase::EnvironmentMips,
    GpuKernelPhase::EnvironmentProjection,
    GpuKernelPhase::EnvironmentDiffuse,
    GpuKernelPhase::EnvironmentPrefilter,
    GpuKernelPhase::EnvironmentDfg,
];

pub(super) fn validate(
    gpu: &GpuFrameTiming,
    frame_index: u64,
    cook_required: bool,
    dfg_required: bool,
) -> Result<(), String> {
    if gpu.frame_index != frame_index || (!cook_required && dfg_required) {
        return Err("环境阶段查询帧身份或Cook快照不一致".into());
    }
    let phases: Vec<_> = gpu
        .kernels
        .iter()
        .filter(|sample| PHASES.contains(&sample.phase))
        .collect();
    let expected = if cook_required {
        5 + usize::from(dfg_required)
    } else {
        0
    };
    let parents = gpu
        .passes
        .iter()
        .filter(|sample| sample.pass == ProductionPass::EnvironmentCook)
        .count();
    if parents != usize::from(cook_required) || phases.len() != expected {
        return Err("实际环境Cook缺少/重复父阶段或六/五/零细阶段".into());
    }
    for (index, sample) in phases.iter().enumerate() {
        if sample.phase != PHASES[index]
            || sample.view_index != 0
            || sample.scan_level != 0
            || !sample.duration_ms.is_finite()
            || sample.duration_ms < 0.0
        {
            return Err("环境细阶段顺序、索引或有效时间不满足实际查询合同".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use xor_render::production::{GpuKernelTiming, GpuPassTiming};

    fn sample(dfg: bool) -> GpuFrameTiming {
        GpuFrameTiming {
            environment_batch: None,
            upload_work: None,
            timestamp_span: None,
            frame_index: 31,
            total_ms: 1.0,
            passes: vec![GpuPassTiming {
                pass: ProductionPass::EnvironmentCook,
                duration_ms: 1.0,
            }],
            kernels: PHASES[..5 + usize::from(dfg)]
                .iter()
                .map(|&phase| GpuKernelTiming {
                    phase,
                    view_index: 0,
                    scan_level: 0,
                    duration_ms: 0.1,
                })
                .collect(),
        }
    }

    #[test]
    fn cold_reused_dfg_and_ready_queries_match_their_encoded_frame() {
        assert!(validate(&sample(true), 31, true, true).is_ok());
        assert!(validate(&sample(false), 31, true, false).is_ok());
        let mut ready = sample(false);
        ready.passes.clear();
        ready.kernels.clear();
        assert!(validate(&ready, 31, false, false).is_ok());
        assert!(validate(&sample(true), 32, true, true).is_err());
        assert!(validate(&sample(true), 31, false, false).is_err());
        assert!(validate(&ready, 31, false, true).is_err());
    }

    #[test]
    fn missing_duplicate_or_wrong_metadata_queries_cannot_publish_complete_cost() {
        let mut invalid = sample(true);
        invalid.kernels.remove(2);
        assert!(validate(&invalid, 31, true, true).is_err());
        let mut invalid = sample(true);
        invalid.kernels[2].phase = GpuKernelPhase::EnvironmentDiffuse;
        assert!(validate(&invalid, 31, true, true).is_err());
        let mut invalid = sample(true);
        invalid.kernels[0].view_index = 1;
        assert!(validate(&invalid, 31, true, true).is_err());
        let mut invalid = sample(true);
        invalid.kernels[0].duration_ms = f64::NAN;
        assert!(validate(&invalid, 31, true, true).is_err());
        let mut invalid = sample(true);
        invalid.passes.clear();
        assert!(validate(&invalid, 31, true, true).is_err());
    }
}
