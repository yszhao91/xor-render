//! 真实捕获的完整链接序列观察；只作同一编译器版本的CPU稳定性门，不是GPU/cache命中证明。
mod fixture;
mod process;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(super) const CAPTURE_ENV: &str = "XOR_XSL_STABILITY_INPUTS";
pub(super) const PYTHON_ENV: &str = "XOR_XSL_STABILITY_PYTHON";
pub(super) const OUTPUT_ENV: &str = "XOR_XSL_STABILITY_OUTPUT_DIR";
pub(super) const FILE_LIMIT: usize = 64 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
pub(super) struct Record {
    schema: String,
    pid: u32,
    round: usize,
    exe: std::path::PathBuf,
    compiler_fingerprint: String,
    capture_manifest_sha256: String,
    snapshots: Vec<Snapshot>,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Snapshot {
    case_index: usize,
    domain: String,
    language: String,
    target_naga_bits: u64,
    author_sha256: String,
    frontend_source_sha256: String,
    host_sha256: String,
    /// 全Module的原Debug文本，仅观察当前版本arena次序，不是可信IR序列化/程序摘要。
    ir: String,
    /// 同一生产Surface导出API的最终原文，保其全部布局/一致性验证。
    wgsl: String,
}
pub(super) fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub(super) fn observe(round: usize) -> Record {
    let (capture_manifest_sha256, snapshots) = fixture::snapshots();
    Record {
        schema: "XOR_SURFACE_LINK_STABILITY_CPU_V1".into(),
        pid: std::process::id(),
        round,
        exe: std::env::current_exe().unwrap(),
        compiler_fingerprint: crate::shader_module::compiler_fingerprint()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
        capture_manifest_sha256,
        snapshots,
    }
}
pub(super) fn same(expected: &Record, actual: &Record) {
    assert_eq!(expected.schema, actual.schema);
    assert_eq!(expected.exe, actual.exe);
    assert_eq!(expected.compiler_fingerprint, actual.compiler_fingerprint);
    assert_eq!(
        expected.capture_manifest_sha256,
        actual.capture_manifest_sha256
    );
    assert_eq!(expected.snapshots.len(), 8);
    assert_eq!(actual.snapshots.len(), 8);
    for (left, right) in expected.snapshots.iter().zip(&actual.snapshots) {
        same_snapshot(left, right);
    }
}
fn same_snapshot(left: &Snapshot, right: &Snapshot) {
    // 完整字符串与字段比较；哈希只用于失败定位，不能替代逐字节相等。
    assert!(
        left == right,
        "{} / {} 链接序列变化：IR {} -> {}，WGSL {} -> {}",
        left.domain,
        left.language,
        hash(left.ir.as_bytes()),
        hash(right.ir.as_bytes()),
        hash(left.wgsl.as_bytes()),
        hash(right.wgsl.as_bytes())
    );
}
fn small_snapshot(python: bool) -> Snapshot {
    let source = "def material():\n    return surface(roughness=param(\"roughness\"))\n";
    let compiled = if python {
        crate::compile_python(source, "small-stable.xsl").unwrap()
    } else {
        std::sync::Arc::new(crate::CompiledMaterialProgram::Wgsl(super::program(
            super::SIMPLE,
        )))
    };
    let program = compiled.as_wgsl().unwrap();
    // 每个helper均被真实fragment调用；互相独立，旧HashMap遍历会直接影响导入顺序。
    let helpers = (0..10)
        .map(|i| format!("fn stable_helper_{i}(v:f32)->f32{{return v+{i}.0;}}\n"))
        .collect::<String>();
    let calls = (0..10)
        .map(|i| format!("stable_helper_{i}(position.x)"))
        .collect::<Vec<_>>()
        .join("+");
    let output = format!("vec4<f32>(s.emissive,s.roughness)+vec4<f32>(({calls})*0.001)");
    let (iface, host) = super::host_with_output(program, &helpers, &output);
    let linked = crate::native_wgsl::link_host(
        program,
        &host,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    let wgsl = crate::native_wgsl::link_host_wgsl(
        program,
        &host,
        &iface.bindings,
        Default::default(),
        Default::default(),
    )
    .unwrap();
    Snapshot {
        case_index: usize::from(python),
        domain: "Small/Surface".into(),
        language: if python { "python" } else { "native" }.into(),
        target_naga_bits: 0,
        author_sha256: hash(program.author_source().as_bytes()),
        frontend_source_sha256: hash(if python {
            source.as_bytes()
        } else {
            super::SIMPLE.as_bytes()
        }),
        host_sha256: hash(host.as_bytes()),
        ir: format!("{linked:#?}"),
        wgsl,
    }
}
#[test]
fn independent_helpers_keep_default_surface_sequence_stable() {
    for python in [false, true] {
        let first = small_snapshot(python);
        for _ in 1..8 {
            same_snapshot(&first, &small_snapshot(python));
        }
    }
}
#[test]
#[ignore = "Root显式提供四真实Host/原Python捕获路径；CPU八轮，不启动GPU"]
fn captured_surface_sequences_are_stable_within_one_process() {
    let directory = process::directory("within");
    let expected = observe(0);
    let mut total = process::save(&directory.join("round-0.json"), &expected);
    for round in 1..8 {
        let actual = observe(round);
        total = total
            .checked_add(process::save(
                &directory.join(format!("round-{round}.json")),
                &actual,
            ))
            .unwrap();
        assert!(total <= 256 * 1024 * 1024, "八轮CPU原件总量独立上限256MiB");
        same(&expected, &actual);
    }
    println!(
        "CPU同进程8轮，每轮8个真实Surface case；完整IR/WGSL原件：{}",
        directory.display()
    );
}
