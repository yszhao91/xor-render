//! 帧身份完整的开发基线报告，不声称 Surface 帧率或生产画质通过。

use super::{
    arguments::{Arguments, ChangeCase, EnvironmentChoice},
    environment::EnvironmentSourcePreparation,
    runner::sampling::Samples,
};
use serde::Serialize;
use serde_json::{json, Value};
use xor_render::production::{
    GpuFrameTiming, ProductionFrameDiagnostics, ProductionPass, ENVIRONMENT_COOK_ALGORITHM_ID,
};

#[derive(Serialize)]
pub(super) struct FrameSample {
    pub input_cpu_us: f64,
    pub render_cpu_us: f64,
    pub diagnostics: ProductionFrameDiagnostics,
    pub gpu: Option<GpuFrameTiming>,
    /// renderer 编码前/后时间戳：含上传/重放、Raster/Post 与内部查询复制，排除 Surface/UI。
    pub gpu_encoded_render_ms: Option<f64>,
}

pub(super) fn report(
    args: &Arguments,
    adapter: Value,
    samples: Samples,
    source: Option<EnvironmentSourcePreparation>,
) -> Value {
    let Samples {
        frames,
        cold_frame,
        environment_cook_frames,
        coverage,
    } = samples;
    let render_cpu: Vec<_> = frames.iter().map(|s| s.render_cpu_us).collect();
    let input_cpu: Vec<_> = frames.iter().map(|s| s.input_cpu_us).collect();
    let gpu: Vec<_> = frames
        .iter()
        .filter_map(|s| s.gpu.as_ref().map(|gpu| gpu.total_ms))
        .collect();
    let encoded_gpu: Vec<_> = frames
        .iter()
        .filter_map(|s| s.gpu_encoded_render_ms)
        .collect();
    let local_cs = pass_samples(&frames, &[ProductionPass::LocalLightTiles]);
    let hdr = pass_samples(&frames, &[ProductionPass::HdrForward]);
    let light_directory = light_pass_samples(&frames, true, false);
    let light_compute = light_pass_samples(&frames, false, false);
    let light_and_hdr = light_pass_samples(&frames, false, true);
    let environment_cook =
        pass_samples(&environment_cook_frames, &[ProductionPass::EnvironmentCook]);
    let cook_cpu: Vec<_> = environment_cook_frames
        .iter()
        .map(|s| s.render_cpu_us)
        .collect();
    let cook_encoded: Vec<_> = environment_cook_frames
        .iter()
        .filter_map(|s| s.gpu_encoded_render_ms)
        .collect();
    let hdr_stable =
        args.environment == EnvironmentChoice::Hdr && matches!(args.case, ChangeCase::Stable);
    json!({"schema_version":2,"status":"measured","scope":"synthetic_instancing_headless_ordered_batches",
        "production_acceptance":"UNMEASURED","present_interval_ms":null,"fps":null,
        "config":args,"adapter":adapter,"quality":{"output":"Rgba8UnormSrgb","hdr":"Rgba16Float","shadows":if args.local_lights>0 {"disabled"} else {"low_no_casters"},
        "default_sun":args.local_lights==0,"bloom":true,"style":args.display_style,
        "environment":args.environment,"environment_background":"现有预览背景；未实现HDR天空采样"},
        "summary":{"render_cpu_us":percentiles(&render_cpu),"input_cpu_us":percentiles(&input_cpu),"gpu_ms":percentiles(&gpu),
            "gpu_encoded_render_ms":percentiles(&encoded_gpu),
            "local_light_tiles_ms":optional_percentiles(&local_cs),"hdr_forward_ms":optional_percentiles(&hdr),
            "local_light_directory_ms":optional_percentiles(&light_directory),
            "local_light_compute_ms":optional_percentiles(&light_compute),
            "local_light_and_hdr_ms":optional_percentiles(&light_and_hdr),
            "environment_cook_ms":optional_percentiles(&environment_cook),
            "environment_cook_render_cpu_us":optional_percentiles(&cook_cpu),
            "environment_cook_encoded_render_ms":optional_percentiles(&cook_encoded),
            "environment_cook_max_encoded_render_ms":cook_encoded.iter().copied().reduce(f64::max),
            "uploaded_instance_bytes":frames.iter().map(|s|s.diagnostics.uploaded_instance_bytes).sum::<u64>(),
            "uploaded_material_parameter_bytes":frames.iter().map(|s|s.diagnostics.uploaded_material_parameter_bytes).sum::<u64>(),
            "copied_material_parameter_bytes":frames.iter().map(|s|s.diagnostics.copied_material_parameter_bytes).sum::<u64>(),
            "material_bind_groups_created":frames.iter().map(|s|s.diagnostics.material_bind_groups_created).sum::<u32>(),
            "scene_assembly_frames":frames.iter().filter(|s|s.diagnostics.scene_mesh_rebuilt).count(),
            "geometry_upload_frames":frames.iter().filter(|s|s.diagnostics.uploaded_vertex_bytes + s.diagnostics.uploaded_index_bytes > 0).count(),
            "geometry_rebuild_frames":frames.iter().filter(|s|s.diagnostics.scene_mesh_rebuilt).count()},
        "environment_source_preparation":source,
        "environment_measurement":{
            "algorithm_contract":ENVIRONMENT_COOK_ALGORITHM_ID,
            "steady_contract":if hdr_stable {"passed_actual_ready_zero_source_cook_params_new_bindings"} else {"not_requested_for_this_case"},
            "steady_contract_frames":if hdr_stable {frames.len()} else {0},
            "cook_sample_scope":"同一启动源的实际首次/未Ready重复Cook帧；不是独立冷启动分布",
            "cold_render_cpu_scope":"首次render调用；源准备、设备请求、renderer构造和输出附件创建位于该计时之外",
            "cook_timer_scope":"EnvironmentCook外层与Convert/空间mips/Projection/diffuse/prefilter/DFG实际首末ComputePass跨度分别记录；含GPU空隙，不是指令计时",
            "allocation_capacity_scope":"诊断memory为实际资源分配的逻辑容量；未测驱动VRAM、物理驻留或峰值",
            "projection_capacity_scope":"两张RGBA32F grid各98304B，仅冷预处理使用，由GPU写入；不是源Copy字节",
            "v2_capacity_delta_scope":"同配置相较V1冷包增加两grid196608B及slab3072B，共199680B；Ready常驻容量不增加",
            "quality_comparison":"同一renderer/画质配置的功能成本；Preview与HDR照明不同，不声称画质相等或加速"
        },
        "environment_cook_frames":environment_cook_frames,
        "gpu_timing_coverage":coverage,"cold_frame":cold_frame,"frames":frames})
}

/// 使用本帧真实图声明选择样本；新目录三个Pass不能从CS+HDR成本中漏掉。
fn light_pass_samples(frames: &[FrameSample], directory_only: bool, include_hdr: bool) -> Vec<f64> {
    frames
        .iter()
        .filter_map(|frame| {
            let measured = &frame.gpu.as_ref()?.passes;
            let wanted: Vec<_> = frame
                .diagnostics
                .passes
                .iter()
                .copied()
                .filter(|pass| {
                    (if directory_only {
                        crate::light_stages::directory_stage(*pass).is_some()
                    } else {
                        crate::light_stages::is_light_pass(*pass)
                    }) || (include_hdr && *pass == ProductionPass::HdrForward)
                })
                .collect();
            if wanted.is_empty() {
                return None;
            }
            wanted.iter().try_fold(0.0, |sum, pass| {
                measured
                    .iter()
                    .find(|sample| sample.pass == *pass)
                    .map(|sample| sum + sample.duration_ms)
            })
        })
        .collect()
}

fn pass_samples(frames: &[FrameSample], passes: &[ProductionPass]) -> Vec<f64> {
    frames
        .iter()
        .filter_map(|frame| {
            let measured = &frame.gpu.as_ref()?.passes;
            // 先按同一frame身份求CS+HDR，再取分位数，不能直接相加各Pass的P95。
            passes.iter().try_fold(0.0, |sum, pass| {
                measured
                    .iter()
                    .find(|sample| sample.pass == *pass)
                    .map(|sample| sum + sample.duration_ms)
            })
        })
        .collect()
}

fn optional_percentiles(samples: &[f64]) -> Value {
    if samples.is_empty() {
        Value::Null
    } else {
        percentiles(samples)
    }
}

fn percentiles(samples: &[f64]) -> Value {
    let mut samples = samples.to_vec();
    samples.sort_by(f64::total_cmp);
    let at = |percent: usize| samples[(samples.len() * percent).div_ceil(100).saturating_sub(1)];
    json!({"p50":at(50),"p95":at(95),"p99":at(99),"count":samples.len()})
}
