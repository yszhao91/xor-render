//! 子进程只运行当前测试EXE的一个显式ignored测试，原件有界落既有工作区，不创建target。
use super::*;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
const CHILD_ENV: &str = "XOR_XSL_STABILITY_CHILD_RESULT";
static NEXT: AtomicU64 = AtomicU64::new(0);
pub(super) fn directory(label: &str) -> PathBuf {
    let base = std::env::var_os(OUTPUT_ENV).map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.tmp/xsl-link-stability-cpu"),
        PathBuf::from,
    );
    std::fs::create_dir_all(&base).unwrap();
    let path = base.join(format!(
        "{label}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&path).unwrap();
    path
}
pub(super) fn save(path: &Path, record: &Record) -> usize {
    let bytes = serde_json::to_vec(record).unwrap();
    assert!(
        bytes.len() <= FILE_LIMIT,
        "CPU观察原件独立上限64MiB，不扩大Shader公开额度"
    );
    std::fs::write(path, &bytes).unwrap();
    bytes.len()
}
#[test]
#[ignore = "仅由跨进程CPU父测试以同一EXE调起；需要显式捕获路径"]
fn export_link_sequences_for_parent() {
    let path = PathBuf::from(std::env::var_os(CHILD_ENV).expect("缺少父测试结果路径"));
    let record = observe(0);
    save(&path, &record);
    println!(
        "CPU child pid={} exe={} cases={}",
        record.pid,
        record.exe.display(),
        record.snapshots.len()
    );
}
fn child(directory: &Path, index: usize) -> Record {
    let output = directory.join(format!("child-{index}.json"));
    let exe = std::env::current_exe().unwrap();
    let qualified = concat!(module_path!(), "::export_link_sequences_for_parent");
    let name = qualified.split_once("::").unwrap().1;
    let result = Command::new(&exe)
        .args([
            "--exact",
            name,
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, &output)
        .output()
        .unwrap();
    std::fs::write(
        directory.join(format!("child-{index}.stdout.raw")),
        &result.stdout,
    )
    .unwrap();
    std::fs::write(
        directory.join(format!("child-{index}.stderr.raw")),
        &result.stderr,
    )
    .unwrap();
    assert!(
        result.status.success(),
        "CPU子测试首红保留于{}",
        directory.display()
    );
    assert!(result.stderr.is_empty(), "不能忽略子测试异常输出");
    assert!(output.metadata().unwrap().len() <= FILE_LIMIT as u64);
    let record: Record = serde_json::from_slice(&std::fs::read(output).unwrap()).unwrap();
    assert_ne!(record.pid, std::process::id());
    assert_eq!(record.exe, exe);
    record
}
#[test]
#[ignore = "Root显式CPU跨进程稳定性门；串行两个子进程，无Device/GPU"]
fn captured_surface_sequences_are_stable_across_processes() {
    let directory = directory("across");
    let first = child(&directory, 0);
    let second = child(&directory, 1);
    assert_ne!(first.pid, second.pid);
    same(&first, &second);
    println!(
        "CPU跨进程{} / {}完整序列原件：{}",
        first.pid,
        second.pid,
        directory.display()
    );
}
