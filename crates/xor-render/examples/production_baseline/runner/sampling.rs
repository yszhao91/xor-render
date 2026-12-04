//! 帧身份完整的串行采样；Cold与重复Cook可共享同一GPU查询，不互相消费。
use super::super::{
    arguments::{Arguments, ChangeCase, EnvironmentChoice},
    environment, fixtures,
    output::FrameSample,
};
use super::{depth_lights, FORMAT};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use xor_render::{
    canvas::RenderCanvasRequest,
    canvas_scene::CanvasSceneSnapshot,
    canvas_wgpu::{WgpuCanvasRenderer, WgpuCanvasTarget},
    production::{GpuTimingCoverage, ProductionPass, RenderAssetSnapshot},
};
#[path = "sampling/environment_phases.rs"]
mod environment_phases;
pub(super) struct SamplingContext<'a> {
    pub args: &'a Arguments,
    pub renderer: &'a mut WgpuCanvasRenderer,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub view: &'a wgpu::TextureView,
    pub requests: &'a [RenderCanvasRequest],
    pub scene: &'a mut CanvasSceneSnapshot,
    pub assets: &'a mut RenderAssetSnapshot,
    pub started: Instant,
}
pub(in super::super) struct Samples {
    pub frames: Vec<FrameSample>,
    pub cold_frame: Option<FrameSample>,
    pub environment_cook_frames: Vec<FrameSample>,
    pub coverage: GpuTimingCoverage,
}
pub(super) fn run(context: SamplingContext<'_>) -> Result<Samples, String> {
    let SamplingContext {
        args,
        renderer,
        device,
        queue,
        view,
        requests,
        scene,
        assets,
        started,
    } = context;
    let mut environment_contract = environment::FrameContract::new(&device.limits());
    let mut frames = Vec::new();
    let mut cold_frame = None;
    let mut environment_cook_frames = Vec::new();
    let mut gpu = BTreeMap::new();
    let mut pending = Vec::new();
    let mut pending_spans = Vec::new();
    let mut encoded_gpu = BTreeMap::new();
    // 尾部额外编码收集延迟样本；不把预热或收尾帧混入正式样本。
    for frame in 0..args.warmup + args.frames + 3 {
        if started.elapsed() > Duration::from_secs(180) {
            return Err("基线超过 180 秒边界".into());
        }
        let measured = (args.warmup..args.warmup + args.frames).contains(&frame);
        let input_started = Instant::now();
        if measured {
            // 受控的完整装配对照，用于量化局部更新收益；不是旧提交的历史基线。
            if args.force_rebuild
                && !matches!(
                    args.case,
                    ChangeCase::Stable | ChangeCase::Camera | ChangeCase::Asset
                )
            {
                assets.meshes[0].revision += 1;
                renderer.set_assets(assets);
            }
            fixtures::change(args, frame - args.warmup, scene, assets, renderer)?;
        }
        let input_cpu_us = input_started.elapsed().as_secs_f64() * 1e6;
        let mut encoder = device.create_command_encoder(&Default::default());
        let span = super::super::gpu_span::GpuSpan::begin(device, &mut encoder);
        let render_started = Instant::now();
        renderer
            .render(
                WgpuCanvasTarget {
                    device,
                    queue,
                    encoder: &mut encoder,
                    color_view: view,
                    resolve_target: None,
                    format: FORMAT,
                    width: args.extent()[0],
                    height: args.extent()[1],
                    sample_count: 1,
                },
                requests,
            )
            .map_err(|e| e.to_string())?;
        let render_cpu_us = render_started.elapsed().as_secs_f64() * 1e6;
        depth_lights::validate(args, renderer.diagnostics())?;
        environment_contract.observe(args, renderer.diagnostics(), measured)?;
        span.finish(&mut encoder);
        pending_spans.push((renderer.diagnostics().frame_index, span));
        if frame == 0 {
            cold_frame = Some(FrameSample {
                input_cpu_us,
                render_cpu_us,
                diagnostics: renderer.diagnostics().clone(),
                gpu: None,
                gpu_encoded_render_ms: None,
            });
        }
        if renderer.diagnostics().environment.cook_required {
            environment_cook_frames.push(FrameSample {
                input_cpu_us,
                render_cpu_us,
                diagnostics: renderer.diagnostics().clone(),
                gpu: None,
                gpu_encoded_render_ms: None,
            });
        }
        if measured {
            frames.push(FrameSample {
                input_cpu_us,
                render_cpu_us,
                diagnostics: renderer.diagnostics().clone(),
                gpu: None,
                gpu_encoded_render_ms: None,
            });
        }
        for sample in &renderer.diagnostics().gpu_samples {
            gpu.insert(sample.frame_index, sample.clone());
        }
        pending.push(encoder.finish());
        if pending.len() == args.deferred_frames {
            queue.submit(pending.drain(..));
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(Duration::from_secs(30)),
                })
                .map_err(|e| e.to_string())?;
            for (id, span) in pending_spans.drain(..) {
                encoded_gpu.insert(id, span.duration_ms(queue.get_timestamp_period())?);
            }
        }
    }
    if !pending.is_empty() {
        queue.submit(pending);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .map_err(|e| e.to_string())?;
        for (id, span) in pending_spans.drain(..) {
            encoded_gpu.insert(id, span.duration_ms(queue.get_timestamp_period())?);
        }
    }
    for frame in &mut frames {
        frame.gpu = gpu.get(&frame.diagnostics.frame_index).cloned();
        frame.gpu_encoded_render_ms = encoded_gpu.get(&frame.diagnostics.frame_index).copied();
    }
    for frame in &mut environment_cook_frames {
        frame.gpu = gpu.get(&frame.diagnostics.frame_index).cloned();
        frame.gpu_encoded_render_ms = encoded_gpu.get(&frame.diagnostics.frame_index).copied();
    }
    if let Some(frame) = &mut cold_frame {
        frame.gpu = gpu.get(&frame.diagnostics.frame_index).cloned();
        frame.gpu_encoded_render_ms = encoded_gpu.get(&frame.diagnostics.frame_index).copied();
    }
    // 延迟返回的gpu_samples可能属于旧冷帧，只核验已按帧号配对的真正样本。
    for frame in frames
        .iter()
        .chain(&environment_cook_frames)
        .chain(cold_frame.iter())
    {
        if let Some(gpu) = &frame.gpu {
            depth_lights::validate_gpu(args, &frame.diagnostics, gpu)?;
            environment_phases::validate(
                gpu,
                frame.diagnostics.frame_index,
                frame.diagnostics.environment.cook_required,
                frame.diagnostics.environment.dfg_cook_required,
            )?;
        }
    }
    if frames
        .iter()
        .any(|frame| frame.gpu.is_none() || frame.gpu_encoded_render_ms.is_none())
    {
        return Err("正式帧的 GPU 查询覆盖不完整，拒绝发布性能结论".into());
    }
    if environment_cook_frames.iter().any(|frame| {
        frame.gpu_encoded_render_ms.is_none()
            || frame.gpu.as_ref().is_none_or(|gpu| {
                !gpu.passes
                    .iter()
                    .any(|pass| pass.pass == ProductionPass::EnvironmentCook)
            })
    }) {
        return Err("实际环境Cook帧查询不完整，拒绝发布冷成本".into());
    }
    if args.environment == EnvironmentChoice::Hdr
        && matches!(args.case, ChangeCase::Stable)
        && frames.iter().any(|frame| {
            frame.gpu.as_ref().is_some_and(|gpu| {
                gpu.passes
                    .iter()
                    .any(|pass| pass.pass == ProductionPass::EnvironmentCook)
            })
        })
    {
        return Err("HDR稳态GPU查询仍包含EnvironmentCook，拒绝发布零Cook结论".into());
    }
    let coverage = renderer.diagnostics().gpu_timing_coverage;
    if coverage.map_failed_frames
        + coverage.invalid_results
        + coverage.slot_exhausted_frames
        + coverage.cancelled_frames
        + coverage.omitted_kernels
        > 0
    {
        return Err("查询失败、无效结果或槽位不足，拒绝发布完整基线".into());
    }
    Ok(Samples {
        frames,
        cold_frame,
        environment_cook_frames,
        coverage,
    })
}
