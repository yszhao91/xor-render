//! 同原Pipeline/Cook/来源证明的单一综合，不以CPU颜色模拟证明GPU GI。
use super::*;
use crate::{
    verify_imported_source_proof, AssetId, EnvironmentImporter, ImportOptions, ImportPipeline,
};
use std::{fs, sync::Arc};

#[test]
fn static_lightmap_real_cook_codec_proof_budget_and_failed_source_keep_author_success() {
    let root = tempfile::tempdir().unwrap();
    let assets = root.path().join("Assets");
    fs::create_dir_all(&assets).unwrap();
    // 非2:1的实际2×2 RGBE，每像素RGB分别包含不同HDR强度。
    let mut hdr = b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\nEXPOSURE=2\n\n-Y 2 +X 2\n".to_vec();
    hdr.extend_from_slice(&[
        128, 64, 32, 132, 64, 128, 32, 133, 32, 64, 128, 134, 128, 128, 128, 131,
    ]);
    let hdr_path = assets.join("baked.hdr");
    fs::write(&hdr_path, &hdr).unwrap();
    let manifest = LightmapManifest {
        version: 1,
        hdr_path: "baked.hdr".into(),
        source_proof: LightmapBakeSourceProof {
            version: 1,
            digest: [23; 32],
        },
        receivers: vec![LightmapReceiver {
            object_id: "room-wall".into(),
            uv_scale: [0.5, 1.0],
            uv_offset: [0.5, 0.0],
        }],
    };
    let path = assets.join("room.lightmap");
    fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    assert!(
        EnvironmentImporter::load_payload(&hdr_path, &Default::default(), &Default::default())
            .is_err()
    );
    let id = AssetId::from_u64(95001);
    let pipeline = pipeline(root.path());
    let options = ImportOptions::default();
    let first = pipeline
        .cook_or_reuse_as(id, &path, &options, "static-lightmap-uv1-v1", 1 << 30)
        .unwrap();
    let proof = first.source_proof.as_ref().unwrap();
    assert_eq!(proof.main.project_path, "Assets/room.lightmap");
    assert_eq!(proof.external.len(), 1);
    assert_eq!(proof.external[0].project_path, "Assets/baked.hdr");
    verify_imported_source_proof(root.path(), &path, proof, 1 << 30).unwrap();
    let plan = probe_lightmap_payload(&first.data, Default::default()).unwrap();
    assert_eq!((plan.width(), plan.height()), (2, 2));
    assert_eq!(plan.rgba32f_bytes().len(), 64);
    let decoded = decode_lightmap_payload(&first.data, Default::default()).unwrap();
    assert_eq!(decoded.rgba32f()[0], [8.0, 4.0, 2.0, 1.0]);
    assert_eq!(decoded.metadata().exposure_product(), 2.0); // 没再次乘2，也没乘1/64。
    assert_eq!(decoded.manifest(), &manifest);
    assert_eq!(
        encode_lightmap_payload(&decoded, Default::default()).unwrap(),
        first.data
    );
    let original_record = fs::read(root.path().join(".xor/import-metadata.json")).unwrap();
    drop(pipeline);
    let pipeline = self::pipeline(root.path());
    let warm = pipeline
        .cook_or_reuse_as(id, &path, &options, "static-lightmap-uv1-v1", 1 << 30)
        .unwrap();
    assert_eq!(warm.version, first.version);
    assert_eq!(warm.data, first.data);
    assert_eq!(warm.source_proof, first.source_proof);
    let mut bad = options.clone();
    bad.metadata.insert("srgb".into(), "true".into());
    assert!(pipeline
        .cook_as(id, &path, &bad, "static-lightmap-uv1-v1", 1 << 30)
        .is_err());
    bad.metadata.clear();
    bad.compression_quality = Some(80);
    assert!(pipeline
        .cook_as(id, &path, &bad, "static-lightmap-uv1-v1", 1 << 30)
        .is_err());
    fs::write(&hdr_path, b"broken old external HDR").unwrap();
    assert!(pipeline
        .cook_or_reuse_as(id, &path, &options, "static-lightmap-uv1-v1", 1 << 30)
        .is_err());
    assert_eq!(pipeline.get_version(&id), Some(first.version));
    assert_eq!(
        fs::read(root.path().join(".xor/import-metadata.json")).unwrap(),
        original_record
    );
    let mut damaged = first.data.clone();
    *damaged.last_mut().unwrap() ^= 1;
    assert!(probe_lightmap_payload(&damaged, Default::default()).is_err());
    assert!(probe_lightmap_payload(
        &first.data,
        LightmapPayloadLimits {
            max_cpu_peak_bytes: 1,
            ..Default::default()
        }
    )
    .is_err());
    let duplicate = LightmapManifest {
        receivers: vec![manifest.receivers[0].clone(); 2],
        ..manifest
    };
    assert!(duplicate.validate(Default::default()).is_err());
}
fn pipeline(root: &std::path::Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(LightmapCookImporter::new()));
    pipeline
}
