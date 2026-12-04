//! 对照未来获准图和当前commit/实际CPU Pass，不只看能力开关。
use super::*;
use crate::production::{CompiledProductionGraph, EnvironmentBatchGraphPlan};

pub(super) fn verify(
    diagnostics: &ProductionFrameDiagnostics,
    graph: &CompiledProductionGraph,
    actual_batch: Option<&EnvironmentBatchGraphPlan>,
    producer: bool,
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut check = |ok: bool, message: &str| {
        if !ok {
            errors.push(message.to_owned());
        }
    };
    let env = &diagnostics.environment;
    check(
        graph.environment_batch() == actual_batch,
        "获准future ENV图与实际commit batch不同",
    );
    let expected_occlusion = if producer {
        OcclusionGraphState::Render {
            seed_nonempty: true,
            view_count: 1,
        }
    } else {
        OcclusionGraphState::Disabled
    };
    check(
        graph.occlusion_state() == expected_occlusion,
        "获准future M1图与实际producer不同",
    );
    let cpu: Vec<_> = diagnostics
        .cpu_pass_timings
        .iter()
        .map(|v| v.pass)
        .collect();
    check(cpu == graph.passes(), "实际CPU Pass编码集合/顺序偏离获准图");
    check(
        env.recorded && env.supported_cook,
        "HDR实际事件/设备Cook能力未记录",
    );
    for pass in [
        ProductionPass::SeedSelection,
        ProductionPass::OccluderDepth,
        ProductionPass::HzbBuild,
    ] {
        check(
            cpu.iter().filter(|&&p| p == pass).count() == usize::from(producer),
            "三M1实际Pass缺失或重复",
        );
    }
    check(
        cpu.contains(&ProductionPass::EnvironmentCook) == env.cook_required,
        "Cook实际Pass与ENV固定事件不符",
    );
    let occlusion = &diagnostics.occlusion_producer;
    check(
        !occlusion.query_enabled && occlusion.enabled == producer,
        "不能启用未来M2或错误producer策略",
    );
    if producer {
        check(
            occlusion.recorded
                && occlusion.view_count == 1
                && occlusion.seed_candidates > 0
                && occlusion.seed_bins > 0,
            "公开Canvas没有实际非空M1目录/视图",
        );
        for nonempty in [
            diagnostics
                .cpu_pass_timings
                .iter()
                .any(|v| v.pass == ProductionPass::SeedSelection && v.work.compute_dispatches > 0),
            diagnostics.cpu_pass_timings.iter().any(|v| {
                v.pass == ProductionPass::OccluderDepth && v.work.indirect_indexed_draw_calls > 0
            }),
            diagnostics
                .cpu_pass_timings
                .iter()
                .any(|v| v.pass == ProductionPass::HzbBuild && v.work.compute_dispatches > 0),
        ] {
            check(nonempty, "图有M1节点但实际工作为空");
        }
    }
    if let Some(update) = &env.update {
        check(env.evaluation_count <= 4_194_304, "原Bounded积分额度被改变");
        check(
            update
                .source_new_bytes
                .checked_add(update.source_replayed_bytes)
                .is_some_and(|b| b <= 8_388_608),
            "原new+replay source额度被改变",
        );
        check(actual_batch.is_some(), "Bounded缺实际batch图身份");
        if let Some(batch) = actual_batch {
            check(
                batch.active_parameters_allocation_id.is_some(),
                "可见active参数票据遗漏",
            );
            check(
                (batch.scope == EnvironmentBatchScope::Cook) == env.cook_required,
                "实际scope与Cook事件不符",
            );
            if batch.scope != EnvironmentBatchScope::Idle {
                check(
                    batch.batch_id == update.batch_id
                        && batch.candidate_generation == update.generation,
                    "绝对batch/generation与本帧ENV进度不符",
                );
            }
        }
    } else {
        let expected = if env.cook_required {
            EnvironmentGraphState::Cook {
                dfg_required: env.dfg_cook_required,
            }
        } else if env.ready {
            EnvironmentGraphState::Ready
        } else {
            EnvironmentGraphState::Fallback
        };
        check(
            graph.environment_state() == expected,
            "Immediate DFG/Ready未来图与实际状态不符",
        );
    }
    errors
}
