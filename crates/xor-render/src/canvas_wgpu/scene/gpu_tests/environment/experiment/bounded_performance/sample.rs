//! 从输入安装至首个完整显示帧保留全部更新帧；失败不筛样本、不改变固定Ready数。
use super::super::sampling::{Frame, Output};
use super::*;
use crate::production::RenderEnvironmentAsset;
use web_time::Instant;

#[derive(serde::Serialize)]
pub(super) struct Sample {
    pub label: String,
    pub policy: EnvironmentUpdatePolicy,
    pub source_width: u32,
    pub reuse_ready_dfg: bool,
    pub environment_stage_timing: bool,
    pub constructor_cpu_ns: u128,
    pub input_cpu_ns: u128,
    pub source_revision: u64,
    pub content_id: [u8; 32],
    pub update_wall_ns: u128,
    pub warmup_update: Vec<Frame>,
    pub update: Vec<Frame>,
    pub ready: Vec<Option<Frame>>,
    pub failures: Vec<String>,
    pub final_refund_bytes: u64,
}

fn published(frame: &Frame, source: &RenderEnvironmentAsset) -> bool {
    let env = &frame.diagnostics.environment;
    env.ready
        && env.update.as_ref().is_none_or(|update| {
            update.candidate.is_none()
                && update.active.as_ref().is_some_and(|active| {
                    active.revision == source.revision() && active.content_id == source.content_id()
                })
        })
}

fn until_published(
    output: &Output,
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    source: &RenderEnvironmentAsset,
    failures: &mut Vec<String>,
) -> Vec<Frame> {
    let mut frames = Vec::new();
    for index in 0..512 {
        match output.frame(renderer, device, queue, None) {
            Ok(frame) => {
                failures.extend(
                    observation::validate(&frame, false)
                        .into_iter()
                        .map(|error| format!("update{index} {error}")),
                );
                let done = published(&frame, source);
                frames.push(frame);
                if done {
                    return frames;
                }
            }
            Err(error) => {
                failures.push(format!("update{index} render {error}"));
                return frames;
            }
        }
    }
    failures.push("固定512实际提交上限未完整发布".into());
    frames
}

pub(super) fn record(
    fixture: &fixture::Fixture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    policy: EnvironmentUpdatePolicy,
    reuse: bool,
    label: &str,
) -> Sample {
    record_with_stage_timing(fixture, device, queue, policy, reuse, true, label)
}

/// 控制实验只预选子阶段仪表；旧验收入口仍固定On，不修改真实工作与父阶段计时。
pub(super) fn record_with_stage_timing(
    fixture: &fixture::Fixture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    policy: EnvironmentUpdatePolicy,
    reuse: bool,
    environment_stage_timing: bool,
    label: &str,
) -> Sample {
    let started = Instant::now();
    let mut config = support::config();
    config.gpu_visibility = false;
    config.environment_update_policy = policy;
    let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
    renderer
        .scene
        .gpu_timer
        .test_set_environment_stage_timing(environment_stage_timing);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    let constructor_cpu_ns = started.elapsed().as_nanos();
    let account = renderer.scene.environment.test_budget();
    let output = Output::new(device);
    let first_input_ns = fixture.inputs(&mut renderer, false);
    let mut failures = Vec::new();
    let warmup_update = if reuse {
        until_published(
            &output,
            &mut renderer,
            device,
            queue,
            &fixture.first.environments[0],
            &mut failures,
        )
    } else {
        Vec::new()
    };
    let input_cpu_ns = if reuse {
        fixture.inputs(&mut renderer, true)
    } else {
        first_input_ns
    };
    let source = if reuse {
        &fixture.updated.environments[0]
    } else {
        &fixture.first.environments[0]
    };
    let started = Instant::now();
    let update = until_published(&output, &mut renderer, device, queue, source, &mut failures);
    let update_wall_ns = started.elapsed().as_nanos();
    let mut ready = Vec::with_capacity(32);
    for index in 0..32 {
        match output.frame(&mut renderer, device, queue, None) {
            Ok(frame) => {
                failures.extend(
                    observation::validate(&frame, true)
                        .into_iter()
                        .map(|error| format!("Ready{index} {error}")),
                );
                ready.push(Some(frame));
            }
            Err(error) => {
                failures.push(format!("Ready{index} render {error}"));
                ready.push(None);
            }
        }
    }
    let total_evals: u64 = update
        .iter()
        .map(|frame| frame.diagnostics.environment.evaluation_count)
        .sum();
    let total_rows: u64 = update
        .iter()
        .map(|frame| frame.diagnostics.environment.source_uploaded_bytes)
        .sum();
    let expected_evals = match (fixture.width, reuse) {
        (1024, false) => 92_804_600,
        (1024, true) => 84_415_992,
        (4096, false) => 195_040_760,
        (4096, true) => 186_652_152,
        _ => unreachable!(),
    };
    if total_evals != expected_evals
        || total_rows != u64::from(source.width()) * u64::from(source.height()) * 8
    {
        failures.push(format!(
            "完整工作不符evals={total_evals}/{expected_evals},source={total_rows}"
        ));
    }
    drop(output);
    drop(renderer);
    let final_refund_bytes = account.used_bytes();
    if final_refund_bytes != 0 {
        failures.push(format!("最后真实owner仍收费{final_refund_bytes}"));
    }
    Sample {
        label: label.into(),
        policy,
        source_width: fixture.width,
        reuse_ready_dfg: reuse,
        environment_stage_timing,
        constructor_cpu_ns,
        input_cpu_ns,
        source_revision: source.revision(),
        content_id: source.content_id(),
        update_wall_ns,
        warmup_update,
        update,
        ready,
        failures,
        final_refund_bytes,
    }
}
