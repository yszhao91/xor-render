//! 样本保留所有预定Ready位置；render Err不挑选幸存帧，退款读者只有真实owner。
use super::*;
use crate::canvas_wgpu::scene::environment::EnvironmentTextureBinding;

#[derive(serde::Serialize)]
pub(in crate::canvas_wgpu::scene::gpu_tests::environment::experiment) struct Sample {
    pub label: String,
    pub lanes: u32,
    pub source_width: u32,
    pub reuse_ready_dfg: bool,
    pub env_stage_instrumentation: bool,
    pub constructor_cpu_ns: u128,
    pub input_cpu_ns: u128,
    pub warmup: Option<Frame>,
    pub cook: Option<Frame>,
    pub ready: Vec<Option<Frame>>,
    pub failures: Vec<String>,
    pub dfg_allocation_reused: Option<bool>,
    pub final_refund_bytes: u64,
}

pub(in crate::canvas_wgpu::scene::gpu_tests::environment::experiment) fn sample(
    fixture: &fixture::Fixture,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    lanes: u32,
    reuse: bool,
    stages: bool,
    label: &str,
) -> Sample {
    let (mut renderer, constructor_cpu_ns) = fixture.renderer(device, lanes, stages);
    let account = renderer.scene.environment.test_budget();
    let output = Output::new(device);
    let mut failures = Vec::new();
    let initial_input_ns = fixture.inputs(&mut renderer, false);
    let mut warmup = None;
    let mut old_dfg: Option<EnvironmentTextureBinding> = None;
    if reuse {
        match output.frame(&mut renderer, device, queue, None) {
            Ok(frame) => {
                failures.extend(
                    contracts::frame(&frame, lanes, true, true, stages)
                        .into_iter()
                        .map(|s| format!("warmup {s}")),
                );
                warmup = Some(frame);
            }
            Err(error) => failures.push(format!("warmup render {error}")),
        }
        state::settle(&mut renderer, device, queue);
        if let Some(outputs) = renderer.scene.environment.test_outputs() {
            old_dfg = Some(outputs.dfg.clone());
            drop(outputs);
        }
        if !renderer.scene.environment.stats().ready {
            failures.push("DFG预备状态未真实Ready".into());
        }
    }
    let input_cpu_ns = if reuse {
        fixture.inputs(&mut renderer, true)
    } else {
        initial_input_ns
    };
    let cook = match output.frame(&mut renderer, device, queue, Some(&format!("{label}-cook"))) {
        Ok(frame) => {
            failures.extend(contracts::frame(&frame, lanes, true, !reuse, stages));
            Some(frame)
        }
        Err(error) => {
            failures.push(format!("cook render {error}"));
            None
        }
    };
    let dfg_allocation_reused = old_dfg.as_ref().map(|old| {
        renderer
            .scene
            .environment
            .test_outputs()
            .is_some_and(|outputs| {
                old.texture == outputs.dfg.texture && old.lease.same_allocation(&outputs.dfg.lease)
            })
    });
    if reuse && dfg_allocation_reused != Some(true) {
        failures.push("ReadyDFG更新没有复用实际DFG分配".into());
    }
    drop(old_dfg);
    let mut ready = Vec::with_capacity(32);
    for index in 0..32 {
        match output.frame(&mut renderer, device, queue, None) {
            Ok(frame) => {
                failures.extend(
                    contracts::frame(&frame, lanes, false, false, stages)
                        .into_iter()
                        .map(|s| format!("Ready{index} {s}")),
                );
                ready.push(Some(frame));
            }
            Err(error) => {
                failures.push(format!("Ready{index} render {error}"));
                ready.push(None)
            }
        }
    }
    drop(output);
    drop(renderer);
    let final_refund_bytes = account.used_bytes();
    if final_refund_bytes != 0 {
        failures.push(format!("最后真实owner退款后仍收费{final_refund_bytes}"));
    }
    Sample {
        label: label.into(),
        lanes,
        source_width: fixture.width,
        reuse_ready_dfg: reuse,
        env_stage_instrumentation: stages,
        constructor_cpu_ns,
        input_cpu_ns,
        warmup,
        cook,
        ready,
        failures,
        dfg_allocation_reused,
        final_refund_bytes,
    }
}
