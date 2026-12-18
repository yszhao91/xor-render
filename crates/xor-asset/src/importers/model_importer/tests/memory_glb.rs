//! 同一真实 GLB 分别由文件和内存入口导入，比较完整生产载荷。
use super::{static_fixture::Fixture, *};

#[test]
fn memory_glb_matches_file_and_checks_ranges_and_limits() {
    let mut fixture = Fixture::new();
    fixture.glb();
    let bytes = std::fs::read(&fixture.path).unwrap();
    let settings = ModelImportSettings::default();
    let importer = ModelImporter::new();
    let expected = importer.load_model(&fixture.path, &settings).unwrap();
    let start = bytes
        .windows(fixture.png.len())
        .position(|s| s == fixture.png)
        .unwrap();
    let mut ranges = std::iter::once(start..start + fixture.png.len()).collect::<Vec<_>>();
    drop(fixture);
    let got = importer
        .load_glb_bytes(bytes.clone(), &settings, Some(&ranges))
        .unwrap();
    assert_eq!(
        encode_model_payload(&expected, Default::default()).unwrap(),
        encode_model_payload(&got, Default::default()).unwrap()
    );
    ranges[0].start += 1;
    assert!(importer
        .load_glb_bytes(bytes.clone(), &settings, Some(&ranges))
        .is_err());
    assert!(importer
        .load_glb_bytes(bytes.clone(), &settings, Some(&[]))
        .is_err());
    assert!(importer
        .load_glb_bytes(b"{}".to_vec(), &settings, None)
        .is_err());
    let limits = ModelImportLimits {
        max_source_bytes: bytes.len() as u64 - 1,
        ..Default::default()
    };
    assert!(importer
        .with_limits(limits)
        .load_glb_bytes(bytes, &settings, None)
        .is_err());
}

#[test]
fn memory_glb_rejects_unselected_external_dependencies_before_loading() {
    let mut fixture = Fixture::new();
    fixture.json["buffers"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"byteLength":4,"uri":"unused.bin"}));
    fixture.glb();
    let error = ModelImporter::new()
        .load_glb_bytes(
            std::fs::read(fixture.path).unwrap(),
            &Default::default(),
            None,
        )
        .expect_err("未使用的外部来源也须拒绝");
    assert!(error.to_string().contains("单个 BIN"));
}
