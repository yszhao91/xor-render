//! 同体真实Context合同：原提交/回读完成同步，不靠sleep或私写计数制造分离。
use super::super::*;
use crate::{canvas_scene::CanvasGizmoMode, production::SceneMsaaMode};
use std::sync::Arc;
use xor_gpu::GpuContext;

fn setup() -> (Arc<GpuContext>, WgpuCanvasRenderer, RenderCanvasRequest) {
    let ctx = draw_count::fixture::context();
    assert_ne!(ctx.adapter().get_info().device_type, wgpu::DeviceType::Cpu);
    let queries = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    assert!(
        ctx.device().features().contains(queries),
        "本专项必须有真实上传查询能力"
    );
    let config = scene_msaa::fixture::config(SceneMsaaMode::Disabled, u64::MAX);
    let mut renderer = WgpuCanvasRenderer::try_with_context(&ctx, FORMAT, 1, config).unwrap();
    let (scene, assets) = scene_msaa::fixture::triangle();
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    let view = scene_msaa::fixture::request(
        "upload-timeline",
        PhysicalCanvasRect::new(0, 0, 64, 64),
        RenderCanvasProfile::Cad,
    );
    (ctx, renderer, view)
}

fn upload_index(renderer: &WgpuCanvasRenderer) -> u64 {
    serde_json::to_value(renderer.diagnostics()).unwrap()["upload_index"]
        .as_u64()
        .expect("当前原renderer必须明确公布已分配上传上界")
}

fn draw(
    renderer: &mut WgpuCanvasRenderer,
    ctx: &Arc<GpuContext>,
    views: &[RenderCanvasRequest],
) -> scene_msaa::fixture::Capture {
    let image =
        scene_msaa::fixture::encode(renderer, ctx, [64, 64], views, 1, true, !views.is_empty())
            .unwrap()
            .submit(ctx);
    ctx.device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    image
}

#[test]
#[ignore = "真实GPU：无视图上传与绘制编号分离，保留有效查询且原图像不变"]
fn gpu_upload_timeline_no_render_advances_only_upload_domain() {
    let (ctx, mut renderer, view) = setup();
    let baseline = draw(&mut renderer, &ctx, std::slice::from_ref(&view));
    let baseline_again = draw(&mut renderer, &ctx, std::slice::from_ref(&view));
    data_layers::fixture::equal("upload-timeline-warm", &baseline_again, &baseline);
    let render = renderer.diagnostics().frame_index;
    let first_upload = upload_index(&renderer);
    let mut observations = Vec::new();
    let mut no_render_samples = Vec::new();
    for offset in 1..=4 {
        draw(&mut renderer, &ctx, &[]);
        assert_eq!(renderer.diagnostics().frame_index, render);
        assert_eq!(upload_index(&renderer), first_upload + offset);
        for sample in &renderer.diagnostics().upload_gpu_samples {
            let work = sample
                .upload_work
                .as_ref()
                .expect("上传查询必须带原跨度归属");
            assert_eq!(sample.frame_index, work.upload_index);
            assert!(sample.frame_index <= upload_index(&renderer));
            if !work.has_renderable_views {
                assert!(sample.frame_index > render, "必须真的出现两个编号分离");
                no_render_samples.push(sample.clone());
            }
        }
        observations.push(serde_json::to_value(renderer.diagnostics()).unwrap());
    }
    assert!(
        no_render_samples.len() >= 3,
        "真实submit/poll后至少回读三个无视图跨度"
    );
    assert_eq!(
        observations[1]["frame_index"],
        observations[2]["frame_index"]
    );
    assert_ne!(
        observations[1]["upload_index"],
        observations[2]["upload_index"]
    );
    assert_ne!(
        observations[1]["upload_gpu_samples"],
        observations[2]["upload_gpu_samples"]
    );
    let actual = draw(&mut renderer, &ctx, std::slice::from_ref(&view));
    assert_eq!(renderer.diagnostics().frame_index, render + 1);
    assert_eq!(upload_index(&renderer), first_upload + 5);
    data_layers::fixture::equal("upload-timeline-render-resumed", &actual, &baseline);
    assert!(actual
        .output
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[..3].iter().any(|&v| v > 0)));
    image::save("upload-timeline-raw-observations", "json", &serde_json::to_vec_pretty(&serde_json::json!({
        "adapter":format!("{:?}", ctx.adapter().get_info()), "features":format!("{:?}", ctx.device().features()),
        "limits":format!("{:?}", ctx.device().limits()), "observations":observations,
        "no_render_upload_samples":no_render_samples, "resumed":renderer.diagnostics(),
        "scope":"原Context/encode/submit/readback；upload上界是分配，不是GPU完成或FPS"
    })).unwrap());
}

#[test]
#[ignore = "真实GPU：取消上传跨度保留分配空洞，不发布假完成样本"]
fn gpu_upload_timeline_cancelled_span_keeps_gap_without_fake_sample() {
    let (ctx, mut renderer, view) = setup();
    let baseline = draw(&mut renderer, &ctx, std::slice::from_ref(&view));
    let render = renderer.diagnostics().frame_index;
    let before = upload_index(&renderer);
    let canceled =
        scene_msaa::fixture::encode(&mut renderer, &ctx, [64, 64], &[], 1, true, false).unwrap();
    let canceled_index = upload_index(&renderer);
    assert_eq!(canceled_index, before + 1);
    drop(canceled);
    for offset in 1..=4 {
        draw(&mut renderer, &ctx, &[]);
        assert_eq!(renderer.diagnostics().frame_index, render);
        assert_eq!(upload_index(&renderer), canceled_index + offset);
        assert!(renderer
            .diagnostics()
            .upload_gpu_samples
            .iter()
            .all(|sample| sample.frame_index != canceled_index));
    }
    assert!(
        renderer
            .diagnostics()
            .upload_gpu_timing_coverage
            .cancelled_frames
            >= 1
    );
    let actual = draw(&mut renderer, &ctx, std::slice::from_ref(&view));
    data_layers::fixture::equal("upload-timeline-cancel-recovery", &actual, &baseline);
}

#[test]
#[ignore = "真实GPU控制：原tracked前置拒绝不分配上传跨度或改变原诊断"]
fn gpu_upload_timeline_rejected_preflight_preserves_original_snapshot() {
    let (ctx, mut renderer, mut view) = setup();
    draw(&mut renderer, &ctx, std::slice::from_ref(&view));
    let before = serde_json::to_value(renderer.diagnostics()).unwrap();
    view.auxiliary_outputs.motion_vectors = true;
    let error = scene_msaa::fixture::encode(&mut renderer, &ctx, [64, 64], &[view], 1, true, false)
        .err()
        .expect("原tracked许可必须在上传开始前拒绝");
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::TrackedGpuFrameRequired
    ));
    assert_eq!(
        serde_json::to_value(renderer.diagnostics()).unwrap(),
        before
    );
}
