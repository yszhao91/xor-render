//! create-only原始证据先保存，再发布完整性；字段缺失不自动变成0或幸存分布。
use super::*;
use serde_json::{json, Value};
use std::{fs::OpenOptions, io::Write};

fn save(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    file.write_all(&bytes)?;
    file.write_all(b"\n")?;
    file.sync_all()
}
fn observed(
    rows: &[&model::Row],
    extract: impl Fn(&model::Observation) -> Option<f64>,
) -> Option<statistics::Distribution> {
    let values: Vec<_> = rows
        .iter()
        .map(|row| {
            if row.observation.failure.is_some() {
                None
            } else {
                extract(&row.observation)
            }
        })
        .collect();
    statistics::distribution(&values)
}
fn domains(rows: &[&model::Row]) -> Value {
    json!({
        "wall_cpu_us": observed(rows, |value| value.wall_cpu_us),
        "profile_validation_cpu_us": observed(rows, |value| value.profiled.map(|p| p.validation_cpu_us)),
        "profile_hash_cpu_us": observed(rows, |value| value.profiled.map(|p| p.hash_cpu_us)),
        "profile_pack_and_arc_cpu_us": observed(rows, |value| value.profiled.map(|p| p.pack_cpu_us)),
        "profile_complete_asset_cpu_us": observed(rows, |value| value.profiled.map(|p| p.total_cpu_us)),
        "import_io_header_decode_validation_cpu_us": observed(rows, |value| value.import_io_header_decode_validation_cpu_us),
        "actual_public_or_reference_asset_cpu_us": observed(rows, |value| value.asset_public_or_reference_cpu_us),
        "independent_second_file_digest_io_cpu_us": observed(rows, |value| value.second_file_digest_io_cpu_us),
    })
}
fn features() -> Value {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    let runtime = json!({"f16c": std::is_x86_feature_detected!("f16c"), "avx": std::is_x86_feature_detected!("avx"), "avx2": std::is_x86_feature_detected!("avx2")});
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let runtime = json!({"x86_runtime_features": null});
    json!({
        "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
        "available_parallelism": std::thread::available_parallelism().map(usize::from).ok(),
        "processor_identifier": std::env::var("PROCESSOR_IDENTIFIER").ok(),
        "cpu_model_declared_by_runner": std::env::var("XOR_RENDER_CPU_MODEL").ok(),
        "number_of_processors_environment": std::env::var("NUMBER_OF_PROCESSORS").ok(),
        "runtime_features": runtime,
        "compile_target_f16c": cfg!(target_feature = "f16c"),
        "compile_target_avx": cfg!(target_feature = "avx"),
        "rustflags_environment_only_not_build_proof": std::env::var("RUSTFLAGS").ok(),
        "clock": "web_time::Instant单调同步wall；未锁频率、功率或CPU负载",
        "cache_policy": "没有刷CPU/file cache；setup和预热已触源，完整SHA核对在timer外也触输出",
        "architecture_limit": "本报告只代表实际运行设备；不推断ARM FPCR或其他设备的性能/位码",
    })
}
pub(super) fn write(path: &Path, run: &model::Run) -> std::io::Result<bool> {
    std::fs::create_dir_all(path)?;
    // 这三份先保存；之后即使汇总出错，原始失败样本不会被只保存成功行所覆盖。
    save(&path.join("e38-cpu-preparation-warmup.json"), &run.warmup)?;
    save(&path.join("e38-cpu-preparation-samples.json"), &run.samples)?;
    save(&path.join("e38-cpu-preparation-inputs.json"), &run.inputs)?;
    let complete = protocol::complete(run);
    let mut paired_count = 0;
    let groups: Vec<_> = protocol::groups()
        .iter()
        .map(|group| {
            let rows: Vec<_> = run
                .samples
                .iter()
                .filter(|row| row.suite == group.suite && row.case == group.case)
                .collect();
            let variants: Vec<_> = group
                .choices
                .iter()
                .map(|choice| {
                    let selected: Vec<_> = rows
                        .iter()
                        .copied()
                        .filter(|row| row.variant == *choice)
                        .collect();
                    json!({"variant": choice, "n": selected.len(), "domains": domains(&selected)})
                })
                .collect();
            let paired = if group.choices.len() == 2 {
                statistics::paired_values(&rows, [group.choices[0], group.choices[1]])
            } else {
                None
            };
            if let Some(values) = &paired {
                paired_count += values.len();
            }
            json!({"suite": group.suite, "case": group.case, "variants": variants,
            "adjacent_pair_raw_speed_fractions": paired,
            "speed_fraction_distribution": paired.as_deref().and_then(statistics::distribution)})
        })
        .collect();
    let failures: Vec<_> = run
        .samples
        .iter()
        .chain(&run.warmup)
        .filter(|row| row.observation.failure.is_some())
        .collect();
    let complete = complete && paired_count == 448;
    let summary = json!({
        "schema_version": 2, "stage": "E38", "status": if complete { "COMPLETE_CPU_OBSERVATIONS" } else { "INCOMPLETE_OR_FAILED" },
        "predefined": {"formal_operation_samples": 1152, "warmup_operation_samples": 176, "adjacent_pairs": 448, "cases_typed": 4, "cases_real_importer": 2},
        "actual": {"formal_operation_samples": run.samples.len(), "warmup_operation_samples": run.warmup.len(), "adjacent_pair_slots": paired_count, "failures": failures.len()},
        "setup_errors": run.setup_errors, "failed_rows": failures, "runtime": features(), "groups": groups,
        "paired_direction": "1-candidate/reference；AB和BA两种相邻顺序按variant还原，每组32对，负值表示回退",
        "rank_contract": "N32中位数=(sorted[15]+sorted[16])/2；nearest-rankP95=sorted[30]；条件中位区间[9,22]覆盖0.9799383929930627，iid假设未验证",
        "timing_contract": {
            "profile_asset": "完整相同body含key/准入/metadata装配；四段时钟仅测试开启，validation省略模式为0；小观察开销不解释为生产算法收益",
            "pack": "half转换+LE写入+原序RGB统计+Vec→Arc；不单称SIMD成本",
            "actual_public": "直接from_payload且profile=false；不可由test prepare hook替代",
            "importer": "实际load_payload完整同步段+参考完整构造或actual public构造+第二次file digest；setup源已释放，EXPOSURE不乘像素",
            "excluded": "source生成、首typed发布验证、Arc clone、输出SHA/逐项核对、drop及JSON序列化不计operation；逐次仅一份输出",
        },
        "limits": "逻辑CPU48N合同不变；未测RSS/分配器/物理VRAM；无GPU/FPS/画质因果结论；失败或残缺不筛选成分布",
    });
    save(&path.join("e38-cpu-preparation-summary.json"), &summary)?;
    Ok(complete)
}
