//! 资产身份适配与持久示例原件的真实Cook消费者；不改变CAD作者依赖语义。

use super::*;
use crate::cook_pipeline::{CookConfig, CookPipeline, CookTask};
use std::path::{Path, PathBuf};

#[test]
fn reversible_asset_identity_and_mutation_keep_stable_dependency_order() {
    let mut graph = DependencyGraph::new();
    graph.add_dependency(AssetId::from_u64(0), AssetId::from_u64(u64::MAX));
    graph.add_dependency(AssetId::from_u64(42), AssetId::from_u64(7));
    let order = || {
        graph
            .topological_sort()
            .unwrap()
            .iter()
            .map(AssetId::as_u64)
            .collect::<Vec<_>>()
    };
    assert_eq!(order(), [7, 42, u64::MAX, 0]);
    assert_eq!(order(), [7, 42, u64::MAX, 0]);
    graph.add_dependency(AssetId::from_u64(u64::MAX), AssetId::from_u64(0));
    assert_eq!(
        graph.topological_sort().unwrap_err(),
        "Circular dependency detected"
    );
    graph.remove_dependency(&AssetId::from_u64(u64::MAX), &AssetId::from_u64(0));
    assert!(!graph.has_circular_dependency());
    graph.replace_dependencies(AssetId::from_u64(42), [AssetId::from_u64(0)]);
    assert_eq!(
        graph
            .topological_sort()
            .unwrap()
            .iter()
            .map(AssetId::as_u64)
            .collect::<Vec<_>>(),
        [u64::MAX, 0, 42]
    );
}

#[test]
fn mixed_workbench_raw_assets_cook_in_task_dependency_order_and_cycles_preserve_outputs() {
    let project = std::env::var_os("XOR_ACCEPTANCE_EXAMPLE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/mixed-workbench")
        });
    let runs = project.parent().unwrap().join(".test-runs");
    std::fs::create_dir_all(&runs).unwrap();
    let directory = tempfile::Builder::new()
        .prefix("algorithm-migration-cook-")
        .tempdir_in(&runs)
        .unwrap();
    assert!(
        directory
            .path()
            .canonicalize()
            .unwrap()
            .starts_with(runs.canonicalize().unwrap())
    );
    let relative = [
        "Models/Constraint.xcm",
        "Models/ParametricFaceOffset.xcm",
        "Assemblies/GearPair.xa",
    ];
    let sources = relative.map(|name| project.join("Assets").join(name));
    let original = sources.each_ref().map(|path| std::fs::read(path).unwrap());
    let ids = relative.map(AssetId::from_virtual_path);
    let outputs = relative.map(|name| directory.path().join(name));
    let config = CookConfig {
        source_dir: project.join("Assets"),
        output_dir: directory.path().into(),
        ..Default::default()
    };
    let mut cook = CookPipeline::new(config.clone());
    // 这里显式定义Cook任务先后关系，验证原管线；不声称它们是CAD文档内的外部引用。
    for index in (0..3).rev() {
        let deps = if index == 0 {
            vec![]
        } else {
            vec![ids[index - 1]]
        };
        cook.add_task(
            CookTask::new(ids[index], sources[index].clone(), outputs[index].clone())
                .with_dependencies(deps),
        );
    }
    assert_eq!(cook.get_cook_order().unwrap(), ids);
    let results = cook.cook_all().unwrap();
    assert_eq!(
        results
            .iter()
            .map(|result| result.asset_id)
            .collect::<Vec<_>>(),
        ids
    );
    assert!(results.iter().all(|result| result.success));
    for index in 0..3 {
        assert_eq!(std::fs::read(&outputs[index]).unwrap(), original[index]);
        assert_eq!(results[index].output_size, original[index].len() as u64);
    }
    let mut cyclic = CookPipeline::new(config);
    cyclic.add_task(
        CookTask::new(ids[0], sources[0].clone(), outputs[0].clone())
            .with_dependencies(vec![ids[1]]),
    );
    cyclic.add_task(
        CookTask::new(ids[1], sources[1].clone(), outputs[1].clone())
            .with_dependencies(vec![ids[0]]),
    );
    assert_eq!(
        cyclic.cook_all().unwrap_err(),
        "Circular dependency detected"
    );
    for index in 0..3 {
        assert_eq!(std::fs::read(&outputs[index]).unwrap(), original[index]);
        assert_eq!(std::fs::read(&sources[index]).unwrap(), original[index]);
    }
    println!(
        "ALGORITHM_COOK_PROJECT {}",
        serde_json::json!({"project":project,"assets":sources,"order":ids.map(|id| id.as_u64()),"input_and_output_bytes_match":true,"cycle_preserves_outputs":true})
    );
}
