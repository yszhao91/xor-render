//! 仅手动Release实验；全部预定样本先落盘，未完成或失败不能形成成功分布。
use super::*;
use crate::production::environment_assets::{identity::content_id, test_support::*};
use serde::Serialize;
use std::{hint::black_box, path::Path};
use web_time::Instant;
mod fixture;
mod importer;
mod measurement;
mod model;
mod protocol;
mod report;
mod statistics;
mod suite;

#[test]
#[ignore = "仅root串行运行Release同程序CPU实验，需XOR_RENDER_EVIDENCE_DIR"]
fn hdr_cpu_preparation_ablation_release_records_all_predetermined_samples() {
    if cfg!(debug_assertions) {
        panic!("必须使用Release测试二进制");
    }
    let output =
        std::env::var_os("XOR_RENDER_EVIDENCE_DIR").expect("必须明确给出create-only证据目录");
    let mut run = model::Run::default();
    // 每次仅持一份真实源；测量行不持资产，计时结束后核对并释放输出再测下一模式。
    for (width, height) in [(1024, 512), (4096, 2048)] {
        for exact in [true, false] {
            match fixture::typed(width, height, exact) {
                Ok(input) => {
                    run.inputs.push(input.report.clone());
                    suite::typed(&input, &mut run);
                }
                Err(error) => run.setup_errors.push(error),
            }
        }
    }
    for maximum in [false, true] {
        importer::run(maximum, &mut run);
    }
    // 序列化、drop、验证和数据生成都排除于各operation计时；先保全全部原始失败。
    let complete = report::write(Path::new(&output), &run).expect("保存完整原始实验记录");
    assert!(
        complete,
        "预定1152正式/176预热/448配对存在缺失或失败，已保留原始记录"
    );
}
