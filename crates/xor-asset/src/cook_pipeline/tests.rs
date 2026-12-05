use super::*;

fn pipeline_with_source() -> (tempfile::TempDir, CookPipeline, AssetId) {
    let directory = tempfile::tempdir().expect("temporary Cook directory");
    let source_dir = directory.path().join("assets");
    let output_dir = directory.path().join("cooked");
    std::fs::create_dir_all(&source_dir).expect("create source directory");
    std::fs::write(source_dir.join("test.asset"), b"version-one").expect("write source");
    let mut pipeline = CookPipeline::new(CookConfig {
        source_dir,
        output_dir,
        ..CookConfig::default()
    });
    assert_eq!(pipeline.scan_assets().expect("scan assets"), 1);
    let asset_id = pipeline.tasks[0].asset_id;
    (directory, pipeline, asset_id)
}

#[test]
fn test_cook_config_default() {
    let config = CookConfig::default();
    assert_eq!(config.platform, TargetPlatform::Windows);
    assert_eq!(config.compression, CompressionLevel::Balanced);
    assert!(config.parallel);
}

#[test]
fn test_cook_task_creation() {
    let id = AssetId::new();
    let task = CookTask::new(id, PathBuf::from("test.png"), PathBuf::from("test.dds"));
    assert_eq!(task.asset_id, id);
    assert!(task.dependencies.is_empty());
}

#[test]
fn test_cook_result_success() {
    let result = CookResult::success(AssetId::new(), 1024, Duration::from_millis(100));
    assert!(result.success);
    assert_eq!(result.output_size, 1024);
    assert!(result.error.is_none());
}

#[test]
fn test_cook_result_failure() {
    let result = CookResult::failure(AssetId::new(), "Test error".to_string());
    assert!(!result.success);
    assert_eq!(result.output_size, 0);
    assert_eq!(result.error, Some("Test error".to_string()));
}

#[test]
fn test_pipeline_creation() {
    let pipeline = CookPipeline::new(CookConfig::default());
    assert_eq!(pipeline.tasks.len(), 0);
}

#[test]
fn test_add_task() {
    let mut pipeline = CookPipeline::new(CookConfig::default());
    pipeline.add_task(CookTask::new(
        AssetId::new(),
        PathBuf::from("test.png"),
        PathBuf::from("test.dds"),
    ));
    assert_eq!(pipeline.tasks.len(), 1);
}

#[test]
fn test_build_dependency_graph() {
    let mut pipeline = CookPipeline::new(CookConfig::default());
    let id1 = AssetId::new();
    let id2 = AssetId::new();
    pipeline.add_task(CookTask::new(
        id1,
        PathBuf::from("a"),
        PathBuf::from("a.out"),
    ));
    pipeline.add_task(
        CookTask::new(id2, PathBuf::from("b"), PathBuf::from("b.out")).with_dependencies(vec![id1]),
    );
    assert!(pipeline.build_dependency_graph().is_ok());
}

#[test]
fn test_cook_order() {
    let mut pipeline = CookPipeline::new(CookConfig::default());
    let id1 = AssetId::new();
    let id2 = AssetId::new();
    pipeline.add_task(CookTask::new(
        id1,
        PathBuf::from("a"),
        PathBuf::from("a.out"),
    ));
    pipeline.add_task(
        CookTask::new(id2, PathBuf::from("b"), PathBuf::from("b.out")).with_dependencies(vec![id1]),
    );
    pipeline.build_dependency_graph().unwrap();

    let order = pipeline.get_cook_order().unwrap();
    assert_eq!(order, vec![id1, id2]);
}

#[test]
fn test_cook_all() {
    let (_directory, mut pipeline, _asset_id) = pipeline_with_source();
    let results = pipeline.cook_all().unwrap();
    assert_eq!(results.len(), 1);
    assert!(results[0].success);
    assert_eq!(results[0].output_size, b"version-one".len() as u64);
    assert_eq!(
        std::fs::read(pipeline.config.output_dir.join("test.asset")).expect("cooked output"),
        b"version-one"
    );
}

#[test]
fn test_incremental_cook() {
    let (_directory, mut pipeline, _asset_id) = pipeline_with_source();
    assert_eq!(pipeline.cook_incremental().unwrap().len(), 1);
    assert!(pipeline.cook_incremental().unwrap().is_empty());

    std::fs::write(
        pipeline.config.source_dir.join("test.asset"),
        b"version-two",
    )
    .expect("update source");
    assert_eq!(
        pipeline
            .cook_incremental()
            .expect("recook changed asset")
            .len(),
        1
    );
    assert_eq!(
        std::fs::read(pipeline.config.output_dir.join("test.asset")).expect("updated output"),
        b"version-two"
    );
}

#[test]
fn test_statistics_and_clear_cache() {
    let (_directory, mut pipeline, _asset_id) = pipeline_with_source();
    pipeline.cook_all().unwrap();
    let stats = pipeline.get_statistics();
    assert_eq!(stats.total_tasks, 1);
    assert_eq!(stats.cooked_assets, 1);

    pipeline.clear_cache();
    assert_eq!(pipeline.get_statistics().cooked_assets, 0);
}

#[test]
fn scan_assets_is_recursive_stable_and_excludes_nested_output() {
    let directory = tempfile::tempdir().expect("temporary Cook directory");
    let source_dir = directory.path().join("assets");
    let output_dir = source_dir.join(".cooked");
    std::fs::create_dir_all(source_dir.join("models")).expect("models directory");
    std::fs::create_dir_all(&output_dir).expect("nested output directory");
    std::fs::write(source_dir.join("z.texture"), b"z").expect("texture");
    std::fs::write(source_dir.join("models").join("hero.mesh"), b"hero").expect("mesh");
    std::fs::write(output_dir.join("old.asset"), b"old").expect("old output");
    let mut pipeline = CookPipeline::new(CookConfig {
        source_dir,
        output_dir,
        ..CookConfig::default()
    });

    assert_eq!(pipeline.scan_assets().expect("scan assets"), 2);
    let paths = pipeline
        .tasks
        .iter()
        .map(|task| task.source_path.to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
    assert!(paths[0].ends_with("models/hero.mesh"));
    assert!(paths[1].ends_with("z.texture"));
    assert_ne!(pipeline.tasks[0].asset_id, pipeline.tasks[1].asset_id);
}
