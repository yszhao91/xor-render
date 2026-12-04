//! 时间戳只接受同编码帧的真实完成样本，回读/等待不计CPU编码耗时。
use super::*;
use crate::production::{GpuFrameTiming, ProductionPass};
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Sample {
    pub(super) label: String,
    pub(super) branch: String,
    pub(super) phase: String,
    pub(super) serial: Option<usize>,
    pub(super) frame_index: u64,
    pub(super) program_creation_delta: u64,
    pub(super) program_creation_total: u64,
    pub(super) program_creation_cpu_ns: u64,
    pub(super) count_resource_prepare_cpu_ns: u64,
    pub(super) cpu_frame_encode_ns: u64,
    pub(super) gpu_completed: Option<GpuFrameTiming>,
    pub(super) actual_count_api_calls: u32,
    pub(super) actual_fixed_api_calls: u32,
    pub(super) source_args_bytes: u64,
    pub(super) count_buffer_bytes: [u64; 7],
}

/// 仅用于首帧或真实replacement；当前owner工厂耗时绝不当Clean本帧费。
pub(super) fn measure(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
    capture_raw: bool,
) -> (f::Capture, Sample) {
    let before = support::creations(renderer);
    let started = web_time::Instant::now();
    let pending = f::encode(renderer, context, &data::views(scene, [3, 3])).unwrap();
    let encode_ns = u64::try_from(started.elapsed().as_nanos()).unwrap();
    let frame_index = renderer.diagnostics().frame_index;
    // 到此为止是CPU编码；以下submit/readback/device等待全部在计时窗外。
    let capture = pending.submit(context);
    crate::canvas_wgpu::scene::gpu_tests::target_budget::support::wait(context.device());
    renderer
        .scene
        .gpu_timer
        .collect_ready_results(context.device());
    let samples = renderer.scene.gpu_timer.take_samples();
    let matched: Vec<_> = samples
        .iter()
        .filter(|v| v.frame_index == frame_index)
        .cloned()
        .collect();
    let current = matched.first().cloned();
    let total = support::creations(renderer);
    let delta = total.checked_sub(before).unwrap();
    let cache = renderer.scene.draw_count_program_cache.as_ref().unwrap();
    let owner = o::count(renderer).unwrap();
    let sample = Sample {
        label: label.into(),
        branch: String::new(),
        phase: String::new(),
        serial: None,
        frame_index,
        program_creation_delta: delta,
        program_creation_total: total,
        program_creation_cpu_ns: if delta > 0 {
            cache.last_creation_cpu_ns()
        } else {
            0
        },
        count_resource_prepare_cpu_ns: owner.test_prepare_cpu_ns(),
        cpu_frame_encode_ns: encode_ns,
        gpu_completed: current,
        actual_count_api_calls: renderer
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_count_calls,
        actual_fixed_api_calls: renderer
            .diagnostics()
            .work
            .multi_draw_indexed_indirect_calls,
        source_args_bytes: owner.test_source().0.size(),
        count_buffer_bytes: owner.buffer_sizes(),
    };
    save_capture(label, &capture);
    f::json(
        &format!("{label}-cost"),
        serde_json::json!({
        "schema":"XOR_COUNT_PROGRAM_SAMPLE_V1","sample":sample,
        "actual_diagnostics":renderer.diagnostics(),"all_completed_query_samples":samples,
        "actual_count_max":context.indexed_indirect_count_support().max_count().unwrap().get(),
        "cpu_scope":"f::encode：宿主附件/清屏+真实renderer编码+HDR观察probe；不含submit/等待/回读",
        "resource_scope":"当前replacement七Buffer+mapped初始化+BG；不含程序创建",
        "gpu_scope":"同frame_index production查询；不含观察probe及回读",
        "claim":"真实API创建次数非驱动编译次数；不推导FPS或物理VRAM"}),
    );
    if capture_raw {
        packed::verify(renderer, context, label);
    }
    assert_eq!(
        matched.len(),
        1,
        "必须只取得当前编码frame的GPU样本，不用历史或0替代"
    );
    let gpu = sample.gpu_completed.as_ref().unwrap();
    assert!(gpu.total_ms.is_finite() && gpu.total_ms >= 0.0);
    assert!(gpu
        .passes
        .iter()
        .any(|v| v.pass == ProductionPass::GpuDrawCount));
    assert!(sample.actual_count_api_calls > 0);
    (capture, sample)
}

pub(super) fn save_capture(label: &str, capture: &f::Capture) {
    crate::canvas_wgpu::scene::gpu_tests::image::save(label, "rgba", &capture.output);
    crate::canvas_wgpu::scene::gpu_tests::image::save(label, "rgba16f", &capture.hdr);
}

/// 原producer数组逐字核对；history自己的真实scope保留，不改成另一renderer身份。
pub(super) fn equal_sources(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) {
    let a = o::source(actual);
    let b = o::source(reference);
    let args = f::words(context, &a.0, &format!("{label}-actual-args"));
    let ref_args = f::words(context, &b.0, &format!("{label}-reference-args"));
    let visible = f::words(context, outputs(actual), &format!("{label}-actual-visible"));
    let ref_visible = f::words(
        context,
        outputs(reference),
        &format!("{label}-reference-visible"),
    );
    assert_eq!(args, ref_args, "程序缓存不改producer五word");
    assert_eq!(visible, ref_visible);
    if actual.scene.lod_enabled {
        let selected = f::words(
            context,
            actual.scene.lod.as_ref().unwrap().test_outputs()[0],
            &format!("{label}-actual-selected"),
        );
        let ref_selected = f::words(
            context,
            reference.scene.lod.as_ref().unwrap().test_outputs()[0],
            &format!("{label}-reference-selected"),
        );
        assert_eq!(selected, ref_selected);
        super::history::verify(actual, reference, context, label);
    }
}

fn outputs(renderer: &WgpuCanvasRenderer) -> &wgpu::Buffer {
    if renderer.scene.lod_enabled {
        renderer.scene.lod.as_ref().unwrap().test_outputs()[1]
    } else {
        renderer.scene.visibility.as_ref().unwrap().test_outputs().1
    }
}

pub(super) fn equal_args(
    actual: &WgpuCanvasRenderer,
    reference: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) {
    let a = o::source(actual);
    let b = o::source(reference);
    let words = f::words(context, &a.0, &format!("{label}-actual-args"));
    let expected = f::words(context, &b.0, &format!("{label}-reference-args"));
    assert_eq!(words, expected, "nth相同作者输入的完整source参数");
}
