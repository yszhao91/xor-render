//! 同网页场景的有界串行完成采样；复用查询槽，保留全部正式帧与延迟返回的生产Pass样本。
use super::{
    arguments::Arguments,
    gpu_span::GpuSpan,
    lighting,
    output::{self, Output, FORMAT},
    quality,
    report::{self, Sample},
    scene::SceneConfig,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};
use xor_gpu::GpuContext;
use xor_render::canvas_wgpu::{WgpuCanvasAttachments, WgpuCanvasRenderer};

pub(crate) fn run(
    context: &Arc<GpuContext>,
    args: &Arguments,
    errors: &std::sync::Mutex<Vec<String>>,
) -> Result<Value, String> {
    let inputs = [
        30.83332, 35.199993, 3.2525573, 0.25, 0.7, 0.65, 0., 1500., 45., 50.,
    ];
    let config = SceneConfig::checked(&inputs, "shaded")?;
    let mut scene = config.scene();
    lighting::Bench::parse("lighting-mixed")
        .ok_or("同源九灯入口缺失")?
        .bind(&mut scene, lighting::LightingInput::default());
    if scene.objects.len() != 13 || scene.lights.len() != 9 {
        return Err("同源九灯夹具改变".into());
    }
    let request = config.request(args.width, args.height);
    let output = Output::new(context.device(), args.width, args.height);
    let mut rounds = Vec::new();
    for (round, sampled) in [false, true, true, false].into_iter().enumerate() {
        eprintln!("开始round={round} full_sample={sampled}");
        let mut renderer = pollster::block_on(WgpuCanvasRenderer::try_with_context_async(
            context,
            FORMAT,
            1,
            quality::config(true, false, sampled),
        ))
        .map_err(|e| e.to_string())?;
        renderer.set_display_style(config.style);
        renderer.replace_scene(scene.clone());
        let mut gpu = BTreeMap::new();
        let mut samples = Vec::new();
        let mut measured_started = None;
        let mut measure_elapsed = 0.;
        let mut span = None;
        let round_started = Instant::now();
        let mut frame = 0usize;
        let mut tail = 0usize;
        loop {
            if round_started.elapsed() > Duration::from_secs(180) {
                return Err("单轮超过180秒，停止并保留日志".into());
            }
            let measuring = frame >= args.warmup && tail == 0;
            if measuring && measured_started.is_none() {
                measured_started = Some(Instant::now());
            }
            let started = Instant::now();
            let mut encoder = context.create_frame_encoder(Some("原生九灯持续采样"));
            if let Some(span) = &span {
                GpuSpan::restart(span, encoder.encoder_mut())?;
            } else {
                span = Some(GpuSpan::begin(context.device(), encoder.encoder_mut()));
            }
            let encode_started = Instant::now();
            pollster::block_on(renderer.render_frame_async(
                &mut encoder,
                WgpuCanvasAttachments {
                    color_view: &output.color,
                    resolve_target: None,
                    format: FORMAT,
                    width: args.width,
                    height: args.height,
                    sample_count: 1,
                },
                std::slice::from_ref(&request),
            ))
            .map_err(|e| e.to_string())?;
            output
                .blit
                .encode(&mut encoder, &output.color, &output.presented);
            let encode_ms = encode_started.elapsed().as_secs_f64() * 1000.;
            span.as_ref().unwrap().finish(encoder.encoder_mut());
            let submit_started = Instant::now();
            context
                .submit_frame(encoder.finish())
                .map_err(|e| e.to_string())?;
            let submit_ms = submit_started.elapsed().as_secs_f64() * 1000.;
            let wait_started = Instant::now();
            output::wait(context.device())?;
            let wait_ms = wait_started.elapsed().as_secs_f64() * 1000.;
            if !errors.lock().unwrap().is_empty() {
                return Err(format!("GPU存在非预期错误：{:?}", errors.lock().unwrap()));
            }
            let completion_ms = started.elapsed().as_secs_f64() * 1000.;
            let gpu_encoded_ms = span
                .as_ref()
                .unwrap()
                .duration_ms(context.queue().get_timestamp_period())?;
            let diagnostics = renderer.diagnostics();
            for sample in &diagnostics.gpu_samples {
                gpu.insert(sample.frame_index, sample.clone());
            }
            if measuring {
                if diagnostics.scene_programs.frame_created_pipelines != 0
                    || diagnostics.uploaded_vertex_bytes != 0
                    || diagnostics.uploaded_index_bytes != 0
                    || diagnostics.local_lighting.source_local_lights != 9
                {
                    return Err("稳定帧PSO/几何上传/九灯合同不成立".into());
                }
                samples.push(Sample {
                    frame_index: diagnostics.frame_index,
                    encode_ms,
                    submit_ms,
                    wait_ms,
                    completion_ms,
                    gpu_encoded_ms,
                    gpu: None,
                });
                measure_elapsed = measured_started.unwrap().elapsed().as_secs_f64();
                if samples.len() >= args.frames && measure_elapsed >= args.seconds {
                    tail = 1;
                }
                if samples.len() >= 30000 && tail == 0 {
                    return Err("30000帧内未满足测量时长，拒绝截短统计".into());
                }
            } else if tail > 0 {
                tail += 1;
                if tail > 4 {
                    break;
                }
            }
            frame += 1;
        }
        for sample in &mut samples {
            sample.gpu = gpu.remove(&sample.frame_index);
        }
        if samples.iter().any(|s| s.gpu.is_none()) {
            return Err("正式帧生产GPU查询覆盖不完整".into());
        }
        output.capture(
            context,
            &args.output.join(format!(
                "round-{round}-{}.png",
                if sampled { "sampled" } else { "standard" }
            )),
        )?;
        let summary = report::summarize(&samples, measure_elapsed);
        eprintln!("round={round} summary={summary}");
        rounds.push(
            json!({"round":round,"full_sample_shading":sampled,"summary":summary,
            "last_diagnostics":renderer.diagnostics(),"samples":samples}),
        );
        std::fs::write(
            args.output.join("partial.json"),
            serde_json::to_vec_pretty(&rounds).unwrap(),
        )
        .map_err(|e| e.to_string())?;
    }
    let info = context.adapter().get_info();
    Ok(
        json!({"schema":"xor-native-nine-lights/1","adapter":{"name":info.name,"vendor":info.vendor,"device":info.device,"backend":format!("{:?}",info.backend),"driver":info.driver,"driver_info":info.driver_info,"type":format!("{:?}",info.device_type)},
        "instance_flags":format!("{:?}",context.known_instance_flags()),
        "dx12_compiler_policy":"wgpu Auto；实际加载组件另由宿主证据记录，不冒充固定DXC",
        "device_features":format!("{:?}",context.device().features()),"device_limits":format!("{:?}",context.device().limits()),
        "settings":{"width":args.width,"height":args.height,"camera_input":inputs,"warmup_frames":args.warmup,"minimum_frames":args.frames,"minimum_seconds":args.seconds,"objects":13,"source_lights":9,"msaa_samples":4,"fxaa":true,"bloom":true,"tonemap":"ACES","units":"m","scope":"Native Rust Release offscreen, same source fixture/config/common frame and final blit; no OS presentation"},"rounds":rounds}),
    )
}
