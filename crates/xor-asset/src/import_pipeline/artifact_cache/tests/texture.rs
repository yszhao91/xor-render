use super::*;
use crate::{TextureAlphaFilter as Alpha, TextureMipRecipe as Recipe, TextureNormalY as Y};
mod disk_peak;
#[test]
fn cook_artifacts_roles_superset_corruption_joint_limits_and_gc_preserve_authority() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source.png");
    fixture::png(&path);
    let id = AssetId::from_u64(760);
    let options = ImportOptions::default();
    let data = fixture::request(vec![Recipe::LinearData]);
    let all = fixture::request(vec![
        Recipe::Color {
            alpha: Alpha::Independent,
        },
        Recipe::LinearData,
        Recipe::TangentNormal {
            source_y: Y::Positive,
        },
    ]);
    let pipeline = fixture::pipeline(root.path());
    let first = pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &data)
        .unwrap();
    let expanded = pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &all)
        .unwrap();
    assert_eq!(first.imported.version, expanded.imported.version);
    assert_eq!(first.imported.data, expanded.imported.data);
    assert_eq!(
        first.roles[0].data,
        expanded
            .roles
            .iter()
            .find(|v| v.recipe == Recipe::LinearData)
            .unwrap()
            .data
    );
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 2);
    drop(pipeline);
    let pipeline = fixture::pipeline(root.path());
    let cached = pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &data)
        .unwrap();
    assert_eq!(cached.roles.len(), 1);
    assert_eq!(cached.roles[0].data, first.roles[0].data);
    assert_eq!(cached.imported.version, first.imported.version);
    assert_eq!(cached.imported.source_proof, first.imported.source_proof);
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 0);
    pipeline
        .cook_texture_roles_as(id, &path, &options, "artifact/1", &data)
        .unwrap();
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 1);
    let metadata = std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    let cache = pipeline.artifact_cache.as_ref().unwrap();
    let corrupt = {
        let cache = cache.lock();
        let row = cache.entries.values().next().unwrap();
        cache
            .root
            .join("blobs")
            .join(format!("{}.bin", row.blobs[0].digest))
    };
    std::fs::write(&corrupt, b"truncated").unwrap();
    let recovered = pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &all)
        .unwrap();
    assert_eq!(recovered.imported.data, first.imported.data);
    assert_eq!(recovered.imported.version, first.imported.version);
    assert_eq!(pipeline.cook_artifact_cache_stats().producer_calls, 2);
    let denied = TextureRoleImportRequest {
        retained_source_bytes: 1 << 30,
        ..all.clone()
    };
    assert!(pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &denied)
        .is_err());
    assert_eq!(pipeline.get_version(&id), Some(first.imported.version));
    assert_eq!(
        std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        metadata
    );
    let saved = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &all)
        .is_err());
    std::fs::write(&path, saved).unwrap();
    pipeline.clear_cook_artifacts().unwrap();
    assert_eq!(pipeline.cook_artifact_cache_stats().records, 0);
    assert_eq!(pipeline.get_version(&id), Some(first.imported.version));
    assert_eq!(
        std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        metadata
    );
    // 0硬额度连空index的完整temp也无法容纳：明确拒绝，不伪称已清理成功。
    assert!(pipeline
        .set_cook_artifact_cache_limits(CookArtifactCacheLimits {
            max_disk_bytes: 0,
            ..Default::default()
        })
        .is_err());
    assert!(!pipeline.cook_artifact_cache_stats().enabled);
    assert_eq!(pipeline.get_version(&id), Some(first.imported.version));
    assert_eq!(
        std::fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        metadata
    );
    pipeline
        .cook_or_reuse_texture_roles_as(id, &path, &options, "artifact/1", &data)
        .unwrap();
    assert_eq!(pipeline.cook_artifact_cache_stats().records, 0);
    // 双owner失锁不能影响合法Cook；不伪造完整跨进程共享锁。
    let second = fixture::pipeline(root.path());
    assert!(!second.cook_artifact_cache_stats().enabled);
    second
        .cook_or_reuse_texture_roles_as(
            AssetId::from_u64(761),
            &path,
            &options,
            "artifact/1",
            &data,
        )
        .unwrap();
    assert!(second.cook_artifact_cache_stats().last_error.is_some());
    // 普通None与role Some各自命中；执行flavor不能借缓存偷偷改作者receipt。
    pipeline
        .set_cook_artifact_cache_limits(Default::default())
        .unwrap();
    let plain_id = AssetId::from_u64(764);
    let plain = pipeline
        .cook_or_reuse_as(plain_id, &path, &options, "artifact/1", 4096)
        .unwrap();
    let warm = pipeline
        .cook_or_reuse_as(plain_id, &path, &options, "artifact/1", 4096)
        .unwrap();
    assert!(plain.source_proof.is_none());
    assert!(warm.source_proof.is_none());
    assert_eq!(plain.version, warm.version);
    assert_eq!(plain.data, warm.data);
    let producer = pipeline.cook_artifact_cache_stats().producer_calls;
    pipeline
        .cook_as(plain_id, &path, &options, "artifact/1", 4096)
        .unwrap();
    assert_eq!(
        pipeline.cook_artifact_cache_stats().producer_calls,
        producer + 1
    );
    pipeline
        .set_cook_artifact_cache_limits(CookArtifactCacheLimits {
            max_records: 1,
            ..Default::default()
        })
        .unwrap();
    let role = pipeline
        .cook_or_reuse_texture_roles_as(plain_id, &path, &options, "artifact/1", &data)
        .unwrap();
    assert!(role.imported.source_proof.is_some());
    assert_eq!(pipeline.cook_artifact_cache_stats().records, 1);
    assert!(pipeline.cook_artifact_cache_stats().evictions > 0);
    disk_peak::check();
}
