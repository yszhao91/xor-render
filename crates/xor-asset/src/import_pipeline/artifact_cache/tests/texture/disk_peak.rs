//! 合入原纹理综合合同：同长损坏/外部增大/record替换均守住真实temp峰值。
use super::*;

pub(super) fn check() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("large.png");
    image::RgbaImage::from_fn(128, 128, |x, y| image::Rgba([x as u8, y as u8, 96, 255]))
        .save(&path)
        .unwrap();
    let id = AssetId::from_u64(765);
    let options = ImportOptions::default();
    let pipeline = fixture::pipeline(root.path());
    let baseline = produce(&pipeline, id, &path, &options);
    let (blob, record, record_length, index_length) = {
        let cache = pipeline.artifact_cache.as_ref().unwrap().lock();
        let row = cache.entries.values().next().unwrap();
        (
            cache
                .root
                .join("blobs")
                .join(format!("{}.bin", row.blobs[0].digest)),
            cache
                .root
                .join("records")
                .join(format!("{}-{}.json", row.key, row.manifest.digest)),
            row.manifest.bytes,
            std::fs::metadata(cache.root.join("index.json"))
                .unwrap()
                .len(),
        )
    };
    let wire = baseline.data.len() as u64;
    assert!(wire > record_length + 2 * index_length);
    let author = std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    // 原错误将同SHA文件去重：这里长度不变，但旧wire与完整新temp同时live。
    for extra in [0usize, 4096] {
        let broken = vec![0x5a; baseline.data.len() + extra];
        std::fs::write(&blob, &broken).unwrap();
        let current = actual(&pipeline);
        set_limit(&pipeline, current + wire - 1);
        let before = pipeline.cook_artifact_cache_stats();
        let denied = produce(&pipeline, id, &path, &options);
        assert_eq!(denied.data, baseline.data);
        assert_eq!(denied.version, baseline.version);
        assert_eq!(denied.source_proof, baseline.source_proof);
        assert_eq!(std::fs::read(&blob).unwrap(), broken);
        assert_eq!(pipeline.cook_artifact_cache_stats().writes, before.writes);
        assert!(pipeline.cook_artifact_cache_stats().last_error.is_some());
        assert_eq!(
            actual(&pipeline),
            current,
            "准入拒绝没有先写部分temp/record"
        );
        assert_eq!(
            std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
            author
        );
        // 独立真实起点+完整temp恰好额度，不扩大原上限，也不删除原作者票据。
        set_limit(&pipeline, current + wire);
        let repaired = produce(&pipeline, id, &path, &options);
        assert_eq!(repaired.data, baseline.data);
        assert_eq!(repaired.version, baseline.version);
        assert_eq!(std::fs::read(&blob).unwrap(), baseline.data);
        assert_eq!(
            pipeline.cook_artifact_cache_stats().writes,
            before.writes + 1
        );
        assert!(actual(&pipeline) <= current + wire);
    }
    // 有效blob无需temp；同manifest路径被外部增大时，旧实际长度完整参加record峰值。
    let valid_blob = std::fs::read(&blob).unwrap();
    let broken_record = vec![b'?'; record_length as usize + 4096];
    std::fs::write(&record, &broken_record).unwrap();
    let current = actual(&pipeline);
    let before = pipeline.cook_artifact_cache_stats();
    set_limit(&pipeline, current + record_length - 1);
    let denied = produce(&pipeline, id, &path, &options);
    assert_eq!(denied.data, baseline.data);
    assert_eq!(denied.version, baseline.version);
    assert_eq!(std::fs::read(&record).unwrap(), broken_record);
    assert_eq!(std::fs::read(&blob).unwrap(), valid_blob);
    assert_eq!(pipeline.cook_artifact_cache_stats().writes, before.writes);
    assert_eq!(actual(&pipeline), current);
    set_limit(&pipeline, current + record_length);
    let repaired = produce(&pipeline, id, &path, &options);
    assert_eq!(repaired.data, baseline.data);
    assert_eq!(repaired.version, baseline.version);
    assert_eq!(std::fs::metadata(&record).unwrap().len(), record_length);
    assert_eq!(std::fs::read(&blob).unwrap(), valid_blob);
    assert_eq!(
        pipeline.cook_artifact_cache_stats().writes,
        before.writes + 1
    );
    assert!(actual(&pipeline) <= current + record_length);
    assert_eq!(
        std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        author
    );
    check_public_index_peak(&pipeline, root.path(), &author);
    assert_eq!(pipeline.get_version(&id), Some(baseline.version));
}

fn check_public_index_peak(pipeline: &ImportPipeline, project: &Path, author: &[u8]) {
    let cache_root = pipeline
        .artifact_cache
        .as_ref()
        .unwrap()
        .lock()
        .root
        .clone();
    let index_path = cache_root.join("index.json");
    let index = std::fs::read(&index_path).unwrap();
    let current = actual(pipeline);
    let index_bytes = index.len() as u64;
    assert!(index_bytes > 1);
    // 公开缩限不能只看替换后的费用；旧index在完整新temp写完前仍实际存活。
    for limit in [current, current + index_bytes - 1] {
        assert!(pipeline
            .set_cook_artifact_cache_limits(CookArtifactCacheLimits {
                max_disk_bytes: limit,
                ..Default::default()
            })
            .is_err());
        assert_eq!(std::fs::read(&index_path).unwrap(), index);
        assert_eq!(actual(pipeline), current);
        for directory in [
            cache_root.clone(),
            cache_root.join("records"),
            cache_root.join("blobs"),
        ] {
            assert!(std::fs::read_dir(directory).unwrap().all(|entry| {
                entry
                    .unwrap()
                    .path()
                    .extension()
                    .is_none_or(|extension| extension != "tmp")
            }));
        }
        assert_eq!(
            std::fs::read(project.join(".xor/import-metadata.json")).unwrap(),
            author
        );
    }
    // 精确容纳完整temp时才发布index；作者票据、原产物以及目录内容仍同版。
    pipeline
        .set_cook_artifact_cache_limits(CookArtifactCacheLimits {
            max_disk_bytes: current + index_bytes,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(std::fs::read(&index_path).unwrap(), index);
    assert_eq!(actual(pipeline), current);
    assert_eq!(
        std::fs::read(project.join(".xor/import-metadata.json")).unwrap(),
        author
    );
}

fn produce(
    pipeline: &ImportPipeline,
    id: AssetId,
    path: &Path,
    options: &ImportOptions,
) -> ImportResult {
    pipeline
        .cook_or_reuse_as(id, path, options, "artifact/peak", 1 << 20)
        .unwrap()
}
fn set_limit(pipeline: &ImportPipeline, bytes: u64) {
    // 仅测试内更改原cache额度，避免public冷GC先改写被观察的index。
    pipeline
        .artifact_cache
        .as_ref()
        .unwrap()
        .lock()
        .limits
        .max_disk_bytes = bytes;
}
fn actual(pipeline: &ImportPipeline) -> u64 {
    pipeline
        .artifact_cache
        .as_ref()
        .unwrap()
        .lock()
        .actual_disk_bytes()
        .unwrap()
}
