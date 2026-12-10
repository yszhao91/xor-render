//! 防止无效预算、未定义后端或已有报告被误当作有效性能输入。
use super::parse;

fn input(values: &[&str]) -> Result<super::Arguments, String> {
    parse(values.iter().map(|value| (*value).into()))
}

#[test]
fn accepts_explicit_physical_extent_and_backend() {
    let args = input(&[
        "--backend",
        "vulkan",
        "--power",
        "high",
        "--width",
        "1280",
        "--height",
        "720",
    ])
    .unwrap();
    assert_eq!((args.width, args.height), (1280, 720));
    assert_eq!(args.backend, "vulkan");
    assert_eq!(args.power, "high");
}

#[test]
fn rejects_nonfinite_or_out_of_range_budgets() {
    for args in [
        ["--seconds", "NaN"],
        ["--seconds", "inf"],
        ["--seconds", "0"],
        ["--frames", "30001"],
        ["--warmup", "0"],
        ["--width", "0"],
        ["--height", "4097"],
    ] {
        assert!(input(&args).is_err(), "应拒绝{args:?}");
    }
}

#[test]
fn rejects_unknown_and_incomplete_options() {
    for args in [
        vec!["--frames"],
        vec!["--backend", "software"],
        vec!["--fps", "60"],
    ] {
        assert!(input(&args).is_err());
    }
}

#[test]
fn preserves_existing_report() {
    let root = std::env::temp_dir().join(format!("xor-native-report-test-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("report.json");
    std::fs::write(&path, b"existing-evidence").unwrap();
    let result = parse(["--output".into(), root.to_str().unwrap().into()].into_iter());
    assert!(result.is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"existing-evidence");
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}
