//! 全部预选原件先落盘；成本仅描述，不以幸运快帧/单启动源宣称收益。
use super::*;

fn save(label: &str, value: &serde_json::Value) {
    image::save(label, "json", &serde_json::to_vec_pretty(value).unwrap());
}

pub(super) fn run() {
    if cfg!(debug_assertions) {
        panic!("LOD性能必须使用Release测试二进制");
    }
    assert!(
        std::env::var("XOR_RENDER_EVIDENCE_DIR").is_ok(),
        "必须提供全新create-only证据目录"
    );
    let timestamps = std::env::var("XOR_LOD_TIMESTAMPS").as_deref() != Ok("0");
    let (device, queue) = device(timestamps);
    let output = frame::Output::new(&device);
    let mut failures = Vec::new();
    let mut groups = Vec::new();
    for case in model::CASES {
        let fixture = fixture::Fixture::new(case);
        let measure = measurement::Measurement {
            fixture: &fixture,
            output: &output,
            device: &device,
            queue: &queue,
            timestamps,
        };
        let quality = quality::run(&measure);
        save(&format!("e43-lod-{}-quality", case.label), &quality);
        for failure in quality["failures"].as_array().unwrap() {
            failures.push(format!("{} quality {failure}", case.label));
        }
        let mut pairs = Vec::new();
        let mut absolute = [Vec::new(), Vec::new()];
        let mut absolute_gpu = [Vec::new(), Vec::new()];
        for block in 0..model::BLOCKS {
            let mut previous: Option<model::Sample> = None;
            for (slot, lod) in [false, true, true, false].into_iter().enumerate() {
                let sample = measure.sample(block, slot, lod);
                // 保存发生在下一正式样本之前，所有错误/空位置原样保留。
                save(&sample.label, &serde_json::to_value(&sample).unwrap());
                failures.extend(
                    sample
                        .failures
                        .iter()
                        .map(|f| format!("{} {f}", sample.label)),
                );
                for frame in &sample.stable {
                    absolute[usize::from(lod)]
                        .push(frame.frame.as_ref().map(|f| f.render_cpu_ns as f64));
                    absolute_gpu[usize::from(lod)]
                        .push(frame.frame.as_ref().and_then(contracts::whole));
                }
                if let Some(first) = previous.take() {
                    let pair = statistics::pair(&first, &sample);
                    if pair["valid"] != true {
                        failures.push(format!("{}与{}预定配对无效", first.label, sample.label));
                    }
                    pairs.push(pair);
                } else {
                    previous = Some(sample);
                }
            }
        }
        let complete = |values: &[Option<f64>]| {
            let finite: Option<Vec<f64>> = values.iter().copied().collect();
            finite
                .filter(|_| values.len() == 32 * model::STABLE)
                .map(|v| statistics::distribution(&v))
        };
        let group = serde_json::json!({"case":case,"fixture_identity":fixture.identity,
            "fixture_preparation_cpu_ns":fixture.preparation_ns,"quality":quality,
            "statistics":statistics::group(&pairs,timestamps),
            "stable_frame_CPU_off":complete(&absolute[0]),"stable_frame_CPU_on":complete(&absolute[1]),
            "stable_frame_GPU_off":complete(&absolute_gpu[0]),"stable_frame_GPU_on":complete(&absolute_gpu[1]),
            "raw_stable_CPU_off":absolute[0],"raw_stable_CPU_on":absolute[1],
            "raw_stable_GPU_off":absolute_gpu[0],"raw_stable_GPU_on":absolute_gpu[1],
            "fine_triangles_per_source":case.cells*case.cells*2,"coarse_triangles_per_source":2,
            "actual_near":case.near(),"actual_far":case.visible()-case.near(),"actual_cull":case.outside(),
            "ordering":"16固定OFF/ON/ON/OFF block，32相邻对，不随机挑帧",
            "geometry_pressure":"共享共面网格，存在重叠/opaque深度拒绝；不代表通用建筑和PBR负载",
            "shadow_and_base_direct":"阴影禁用；生产阴影与资格回退仍base直绘，本实验不称这些路径受益"});
        save(&format!("e43-lod-{}-group", case.label), &group);
        groups.push(group);
    }
    let report = serde_json::json!({"experiment":"E43_PUBLIC_CANVAS_LOD_ABBA_R1","groups":groups,"failures":failures,
        "actual_backend":format!("{:?}",device.adapter_info().backend),"actual_adapter":device.adapter_info().name,
        "actual_limits":format!("{:?}",device.limits()),"actual_features":format!("{:?}",device.features()),
        "timestamp_period_ns":queue.get_timestamp_period(),"GPU_status":if timestamps {"REQUESTED_REAL_MATCHED_FRAME"}else{"UNMEASURED_EXPLICIT_CPU_ONLY"},
        "output_extent":model::EXTENT,"formal_runs":256,"adjacent_pairs":128,
        "formal_cold_frames":256,"warmup_frames":1024,"formal_stable_frames":2048,"quality_preflight_frames":12,
        "render_cpu_scope":"仅公开Canvas render；不含constructor/input/submit/poll/readback/诊断clone/保存",
        "gpu_scope":"实际生产父query；main为HdrForward，含阶段空隙；独立upload→render跨度另报",
        "clock_or_power_locked":false,"cache_flushed":false,"one_process_fresh_renderer_not_driver_cold":true,
        "failed_samples_not_filtered":true,"logic_capacity_not_VRAM":true,"FPS":null,
        "M2":false,"general_asset_quality":null,"product_default_LOD":false,"automatic_default_change":false});
    save("e43-lod-performance-summary", &report);
    assert!(
        failures.is_empty(),
        "LOD真实生产协议/质量/查询失败={failures:?}"
    );
}
