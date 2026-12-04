//! 原来源证明函数的隔离实验；不推算整体加载、RSS、GPU或Release收益。
use crate::import_pipeline::{
    verify_imported_source_proof, ImportedSourceDependency, ImportedSourceProof,
};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::Path,
    time::Instant,
};

const SOURCE_BYTES: usize = 64 * 1024 * 1024;
const SOURCE_LIMIT: u64 = 64 * 1024 * 1024;
const FORMAL_ROUNDS: usize = 3;

#[derive(Serialize)]
struct Sample {
    operation: &'static str,
    warmup: bool,
    round: usize,
    source_bytes: u64,
    elapsed_ms: f64,
    sha256: String,
    identity_matched: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct Report {
    schema: &'static str,
    // 标签仅是调用方声明，真实编译配置与程序SHA由根代理另行冻结。
    declared_sha2_profile: String,
    debug_assertions: bool,
    os: &'static str,
    arch: &'static str,
    processor_identifier: Option<String>,
    source_bytes: u64,
    source_limit_bytes: u64,
    input_recipe: &'static str,
    source_sha256: Option<String>,
    formal_rounds_per_operation: usize,
    warmup_rounds_per_operation: usize,
    scope: &'static str,
    cache_and_clock_control: &'static str,
    samples: Vec<Sample>,
    mutation_rejection_ms: Option<f64>,
    mutation_preserved_length: bool,
    mutation_content_rejected: bool,
    mutation_error: Option<String>,
    complete: bool,
    setup_error: Option<String>,
}

/// 显式新输出文件；未指定目录或存在同名文件即拒绝，不覆盖历史样本。
#[test]
#[ignore = "必须由根代理串行冻结opt0/opt3程序并指定新输出文件"]
fn isolated_source_proof_fixed_input_cost_experiment() {
    let output = std::env::var_os("XOR_SOURCE_PROOF_EXPERIMENT_OUTPUT")
        .expect("必须指定create-only JSON输出路径");
    let profile = std::env::var("XOR_SOURCE_PROOF_EXPERIMENT_PROFILE")
        .expect("必须声明实际待冻结sha2 profile标签opt0或opt3");
    assert!(matches!(profile.as_str(), "opt0" | "opt3"));
    let output = Path::new(&output);
    let parent = output.parent().expect("输出必须有父目录");
    assert!(parent.is_dir(), "输出父目录必须已存在");
    let mut writer = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .expect("输出文件必须全新且可写");
    let mut report = Report {
        schema: "xor-source-proof-cost-v1",
        declared_sha2_profile: profile,
        debug_assertions: cfg!(debug_assertions),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        processor_identifier: std::env::var("PROCESSOR_IDENTIFIER").ok(),
        source_bytes: SOURCE_BYTES as u64,
        source_limit_bytes: SOURCE_LIMIT,
        input_recipe: "自有字节：byte(i)=(37*(i%65536)+11)%256；64KiB片元重复1024次",
        source_sha256: None,
        formal_rounds_per_operation: FORMAL_ROUNDS,
        warmup_rounds_per_operation: 1,
        scope: "from_bytes包含原路径检查+内存摘要；verify包含原路径/限额检查+文件读取+摘要；排除生成/写源/JSON输出/析构",
        cache_and_clock_control: "单机顺序实验；源刚写入并预热，未清OS缓存、未锁频率/功率；不是物理冷盘或冷启动分布",
        samples: Vec::with_capacity(8),
        mutation_rejection_ms: None,
        mutation_preserved_length: false,
        mutation_content_rejected: false,
        mutation_error: None,
        complete: false,
        setup_error: None,
    };
    if let Err(error) = run(parent, &mut report) {
        report.setup_error = Some(error);
    }
    // 所有已产生样本（含失败）先持久化，之后才执行合同断言。
    serde_json::to_writer_pretty(&mut writer, &report).expect("实验JSON保存失败");
    writer.write_all(b"\n").unwrap();
    writer.sync_all().expect("实验JSON落盘失败");
    assert!(report.setup_error.is_none(), "{:?}", report.setup_error);
    assert!(report.complete, "实验不完整，原始样本已保留");
    assert!(report.samples.iter().all(|row| row.identity_matched));
    assert!(report.mutation_preserved_length);
    assert!(
        report.mutation_content_rejected,
        "真实源突变必须因摘要失效而拒绝：{:?}",
        report.mutation_error
    );
}

fn run(parent: &Path, report: &mut Report) -> Result<(), String> {
    // 临时源与输出位于同一指定磁盘；仅有一个64MiB输入Vec，不另建摘要实现。
    let directory = tempfile::Builder::new()
        .prefix("xor-proof-cost-")
        .tempdir_in(parent)
        .map_err(|error| error.to_string())?;
    let root = directory.path();
    let source = root.join("fixed.proof");
    let tile: Vec<u8> = (0..65_536).map(|i| ((i * 37 + 11) % 256) as u8).collect();
    let bytes = tile.repeat(SOURCE_BYTES / tile.len());
    fs::write(&source, &bytes).map_err(|error| error.to_string())?;
    let start = Instant::now();
    let captured = ImportedSourceDependency::from_bytes(root, &source, &bytes);
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    let captured = match captured {
        Ok(value) => value,
        Err(error) => {
            let error = error.to_string();
            report.samples.push(Sample {
                operation: "from_bytes",
                warmup: true,
                round: 0,
                source_bytes: SOURCE_LIMIT,
                elapsed_ms,
                sha256: String::new(),
                identity_matched: false,
                error: Some(error.clone()),
            });
            return Err(error);
        }
    };
    let sha256 = hexadecimal(&captured.sha256);
    report.source_sha256 = Some(sha256.clone());
    report.samples.push(Sample {
        operation: "from_bytes",
        warmup: true,
        round: 0,
        source_bytes: SOURCE_LIMIT,
        elapsed_ms,
        sha256,
        identity_matched: captured.bytes == SOURCE_LIMIT,
        error: None,
    });
    let proof = ImportedSourceProof {
        main: captured,
        external: Vec::new(),
    };
    measure_verify(root, &source, &proof, true, 0, report);
    for round in 1..=FORMAL_ROUNDS {
        let start = Instant::now();
        let result = ImportedSourceDependency::from_bytes(root, &source, &bytes);
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let (sha256, identity_matched, error) = match result {
            Ok(dependency) => (
                hexadecimal(&dependency.sha256),
                dependency == proof.main,
                None,
            ),
            Err(error) => (String::new(), false, Some(error.to_string())),
        };
        report.samples.push(Sample {
            operation: "from_bytes",
            warmup: false,
            round,
            source_bytes: SOURCE_LIMIT,
            elapsed_ms,
            sha256,
            identity_matched,
            error,
        });
        measure_verify(root, &source, &proof, false, round, report);
    }
    // 同长度原位单字节改动：不是靠长度或更小额度制造伪拒绝。
    let mut file = OpenOptions::new()
        .write(true)
        .open(&source)
        .map_err(|e| e.to_string())?;
    file.seek(SeekFrom::Start(SOURCE_LIMIT / 2))
        .map_err(|e| e.to_string())?;
    file.write_all(&[bytes[SOURCE_BYTES / 2] ^ 1])
        .map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    report.mutation_preserved_length =
        fs::metadata(&source).map_err(|e| e.to_string())?.len() == SOURCE_LIMIT;
    let start = Instant::now();
    let result = verify_imported_source_proof(root, &source, &proof, SOURCE_LIMIT);
    report.mutation_rejection_ms = Some(start.elapsed().as_secs_f64() * 1000.0);
    report.mutation_error = result.err().map(|error| error.to_string());
    report.mutation_content_rejected = report
        .mutation_error
        .as_ref()
        .is_some_and(|error| error.contains("来源证明失效: fixed.proof"));
    report.complete = report.samples.len() == 2 * (FORMAL_ROUNDS + 1);
    Ok(())
}

fn measure_verify(
    root: &Path,
    source: &Path,
    proof: &ImportedSourceProof,
    warmup: bool,
    round: usize,
    report: &mut Report,
) {
    let start = Instant::now();
    let result = verify_imported_source_proof(root, source, proof, SOURCE_LIMIT);
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    report.samples.push(Sample {
        operation: "verify_imported_source_proof",
        warmup,
        round,
        source_bytes: SOURCE_LIMIT,
        elapsed_ms,
        sha256: hexadecimal(&proof.main.sha256),
        identity_matched: result.is_ok(),
        error: result.err().map(|error| error.to_string()),
    });
}

fn hexadecimal(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
