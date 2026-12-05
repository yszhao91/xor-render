//! 小Cook并不代表小作者解析：重复JSON键的临时数组也必须计入工作预算。
use super::*;
#[test]
fn warm_program_source_parse_budget_is_independent_from_small_cook_wire() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    let original = authored_material()
        .to_source_string(AssetId::from_virtual_path)
        .unwrap();
    let count = 600_000_usize;
    // serde按JSON重复键的最后值语义读取；前一个payload仍会产生真实临时Value数组。
    let values = std::iter::repeat_n("0", count)
        .collect::<Vec<_>>()
        .join(",");
    let source = format!("{{\"payload\":[{values}],{}", &original[1..]);
    let path = write(root, MATERIAL_PATH, &source);
    write(root, PROGRAM_PATH, FIRST_PROGRAM);
    let id = AssetId::from_virtual_path(MATERIAL_PATH);
    let options = ImportOptions::default();
    let cold_pipeline = pipeline(root);
    let cold = cold_pipeline
        .cook_or_reuse_as(id, &path, &options, "source-parse-budget", 16 << 20)
        .unwrap();
    // typed程序保留函数/控制流源码，不再假设它是几条常量Graph指令。
    assert!(cold.data.len() < 128 << 10);
    let limits = MaterialImporter::new().cook_artifact_read_limits();
    let charged = (cold.data.len() as u64) * u64::from(limits.decode_multiplier)
        + limits.retained_source_bytes
        + limits.fixed_working_bytes;
    let actual_lower_bound =
        source.len() as u64 + (count * std::mem::size_of::<serde_json::Value>()) as u64;
    assert!(
        charged >= actual_lower_bound,
        "预算必须覆盖真实临时数组，不能只乘Cook字节"
    );
    drop(cold_pipeline);
    let warm = pipeline(root);
    let result = warm
        .cook_or_reuse_as(id, &path, &options, "source-parse-budget", 16 << 20)
        .unwrap();
    assert_eq!(cold.data, result.data);
    assert_eq!(warm.cook_artifact_cache_stats().producer_calls, 0);
}
