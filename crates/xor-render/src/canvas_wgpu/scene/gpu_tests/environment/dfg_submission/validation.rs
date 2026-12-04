//! 使用原独立f64全LUT与原E门；bit参考只检同Device执行稳定性。
use super::super::{gates, oracle};
use super::{
    evidence,
    model::{Artifact, Pacing, Sample, Variant},
};

pub(super) fn submission_contract(sample: &Sample) -> Vec<String> {
    let mut failures = Vec::new();
    let expected_submits = if sample.variant == Variant::OneSubmission {
        1
    } else {
        2
    };
    if sample.submissions.len() != expected_submits {
        failures.push("预定实际提交数不符".into());
    }
    let mut evaluations = 0;
    let mut recipes = 0;
    for (index, submission) in sample.submissions.iter().enumerate() {
        let expected_range = if expected_submits == 1 {
            [0, 2]
        } else {
            [index, index + 1]
        };
        if submission.range != expected_range
            || submission.pipeline_bind_calls != 1
            || submission.recipe_count as usize != expected_range[1] - expected_range[0]
            || submission.evaluations != u64::from(submission.recipe_count) * 4_194_304
            || submission.actual_upload_bytes != 0
            || submission.actual_copy_commands != 0
            || submission.actual_replayed_bytes != 0
            || submission.retained_frame_resources != 2
        {
            failures.push(format!("submit{index}原Recipe/资源/零Copy合同不符"));
        }
        evaluations += submission.evaluations;
        recipes += submission.recipe_count;
    }
    if evaluations != 8_388_608 || recipes != 2 {
        failures.push("完整DFG工作数不符".into());
    }
    if expected_submits == 2 {
        let first = &sample.submissions[0];
        let second = &sample.submissions[1];
        match sample.pacing {
            Pacing::BackToBack => {
                if sample.polls_between_submissions != 0
                    || first.poll_started_ns.is_some()
                    || second.encode_started_ns > first.submit_started_ns
                {
                    failures.push("BackToBack实际间隔存在Poll/晚编码".into());
                }
            }
            Pacing::Paced => {
                if sample.polls_between_submissions != 5
                    || first.poll_wait_ok != Some(true)
                    || first
                        .callback_elapsed_ns
                        .is_none_or(|time| u128::from(time) > second.encode_started_ns)
                    || first
                        .poll_finished_ns
                        .is_none_or(|time| time > second.encode_started_ns)
                {
                    failures.push("Paced实际完成后装配第二批的合同不符".into());
                }
            }
        }
        if first.submit_finished_ns > second.submit_started_ns {
            failures.push("两次Queue.submit宿主顺序错误".into());
        }
    }
    if sample.output.is_none()
        || sample
            .readback
            .as_ref()
            .is_none_or(|r| !r.callback_completed)
    {
        failures.push("实际LUT原件/完成事实缺失".into());
    }
    failures
}

pub(super) fn save_reference() -> Artifact {
    let table = oracle::dfg_table();
    let fine: Vec<_> = table
        .fine
        .iter()
        .flat_map(|v| v.iter().flat_map(|v| v.to_le_bytes()))
        .collect();
    let coarse: Vec<_> = table
        .coarse
        .iter()
        .flat_map(|v| v.iter().flat_map(|v| v.to_le_bytes()))
        .collect();
    let fine_artifact = evidence::save("e39-dfg-sentinel-original-oracle-fine", "rg64f", &fine);
    let coarse_artifact =
        evidence::save("e39-dfg-sentinel-original-oracle-coarse", "rg64f", &coarse);
    let counts: Vec<_> = table
        .coarse_directions
        .iter()
        .zip(&table.fine_directions)
        .flat_map(|(a, b)| a.to_le_bytes().into_iter().chain(b.to_le_bytes()))
        .collect();
    let count_artifact = evidence::save(
        "e39-dfg-sentinel-original-oracle-directions",
        "rg32u",
        &counts,
    );
    evidence::json(
        "e39-dfg-sentinel-original-oracle",
        &serde_json::json!({
            "fine":fine_artifact,"coarse":coarse_artifact,"direction_counts":count_artifact,
            "max_convergence":table.max_convergence,"rmse_convergence":table.rmse_convergence,
            "max_convergence_gate":0.0025,"rmse_convergence_gate":gates::DFG_RMSE/4.0,
            "actual_original_oracle_cpu_seconds":table.elapsed_seconds,
            "oracle_executed_after_all_measured_gpu_operations":true,
            "oracle_cannot_be_a_gpu_timer":true,
        }),
    );
    fine_artifact
}

pub(super) fn evaluate(
    sample: &Sample,
    bytes: Option<&[u8]>,
    same_device_a: Option<&[u8]>,
    reference: &Artifact,
) -> Vec<String> {
    let table = oracle::dfg_table();
    let mut failures = Vec::new();
    if table.max_convergence > 0.0025 || table.rmse_convergence > gates::DFG_RMSE / 4.0 {
        failures.push("原两阶f64参考未过原收敛门".into());
    }
    let mut maximum = 0.0_f64;
    let mut squared = 0.0;
    let mut worst = [0, 0];
    let mut finite = true;
    let mut same_bytes = None;
    let mut metrics = None;
    match bytes {
        Some(bytes) if bytes.len() == 128 * 128 * 8 => {
            same_bytes = same_device_a.map(|a| a == bytes);
            if same_bytes != Some(true) {
                failures.push("与首次同Device实际A的LUT逐byte不同/缺参考".into());
            }
            for (pixel, (raw, expected)) in
                bytes.as_chunks::<8>().0.iter().zip(&table.fine).enumerate()
            {
                let actual: [f64; 4] = std::array::from_fn(|axis| {
                    f64::from(
                        half::f16::from_bits(u16::from_le_bytes([
                            raw[axis * 2],
                            raw[axis * 2 + 1],
                        ]))
                        .to_f32(),
                    )
                });
                if actual.iter().any(|v| !v.is_finite() || *v < 0.0) {
                    finite = false;
                    failures.push(format!("actual像素{pixel}非有限/负值"));
                    continue;
                }
                if actual[2..] != [0.0, 1.0] {
                    failures.push(format!("actual像素{pixel}BA不为0/1"));
                }
                for axis in 0..2 {
                    let error = (actual[axis] - expected[axis]).abs();
                    squared += error * error;
                    if error > maximum {
                        maximum = error;
                        worst = [pixel, axis];
                    }
                }
            }
            if finite {
                let rmse = (squared / 32768.0).sqrt();
                metrics = Some([maximum, rmse]);
                if maximum > gates::DFG_ABSOLUTE || rmse > gates::DFG_RMSE {
                    failures.push(format!("原E门失败maxabs={maximum},rmse={rmse}"));
                }
            }
        }
        _ => failures.push("实际完整DFG LUT字节缺失/长度错误".into()),
    }
    evidence::json(
        &format!("{}-validation", sample.label),
        &serde_json::json!({
            "label":sample.label,"actual":sample.output,"original_f64_fine":reference,
            "same_device_first_a_bytes_equal":same_bytes,"all_finite":finite,"maxabs_rmse":metrics,
            "worst_pixel_axis":worst,"maxabs_gate":gates::DFG_ABSOLUTE,"rmse_gate":gates::DFG_RMSE,
            "failures":failures,"screen_capture_not_a_lut_oracle":true,
        }),
    );
    failures
}
