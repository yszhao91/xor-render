//! 冷链合同只验来源、兼容与预算，不冒称Shader画质或设备性能。
use super::super::*;
use super::{normal_statistics_fixture as fixture, static_fixture::Fixture, uv_fixture};
use crate::TextureNormalStatistics;
#[test]
fn model_statistics_true_source_normal_only_and_signed_scale_roundtrip() {
    let f = Fixture::opaque();
    let old = f.import(Default::default()).unwrap();
    let new = fixture::imported(&f);
    assert_eq!(fixture::version(&old.data), 2);
    assert_eq!(fixture::version(&new.data), 5);
    assert_eq!(
        old.source_proof, new.source_proof,
        "统计与作者共用同一次原文件捕获"
    );
    let old_model = decode_model_payload(&old.data, Default::default()).unwrap();
    let mut model = decode_model_payload(&new.data, Default::default()).unwrap();
    assert_eq!(old_model.meshes, model.meshes);
    assert_eq!(old_model.materials, model.materials);
    for (old, new) in old_model.images.iter().zip(&model.images) {
        assert_eq!(old.recipe, new.recipe);
        assert_eq!(old.texture.mips, new.texture.mips, "原重归一RGB字节不变");
        assert_eq!(old.texture.cooked_bc7, new.texture.cooked_bc7);
        let normal = matches!(new.recipe, crate::TextureMipRecipe::TangentNormal { .. });
        assert_eq!(new.texture.normal_statistics.is_some(), normal);
        if let Some(chain) = &new.texture.normal_statistics {
            chain
                .validate_against_author(
                    new.texture.srgb,
                    new.texture.mip_provenance,
                    new.texture
                        .mips
                        .iter()
                        .map(|m| (m.width, m.height, m.rgba8.as_ref())),
                )
                .unwrap();
        } else {
            assert_eq!(old.texture.encode().unwrap(), new.texture.encode().unwrap());
        }
    }
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        new.data
    );
    for scale in [0.0, -0.0, -f32::MAX, f32::MAX] {
        model.materials[0].normal_scale = scale;
        let bytes = encode_model_payload(&model, Default::default()).unwrap();
        let decoded = decode_model_payload(&bytes, Default::default()).unwrap();
        assert_eq!(decoded.materials[0].normal_scale.to_bits(), scale.to_bits());
    }
}
#[test]
fn model_statistics_selective_v5_preserves_v2_v3_v4_and_dormant_wire() {
    let mut sampler = Fixture::opaque();
    sampler.json["samplers"] = serde_json::json!([{"wrapS":33071}]);
    sampler.json["textures"][0]["sampler"] = serde_json::json!(0);
    for (f, expected) in [
        (Fixture::opaque(), 2),
        (sampler, 3),
        (uv_fixture::dual_uv(), 4),
    ] {
        let old = f.import(Default::default()).unwrap();
        assert_eq!(fixture::version(&old.data), expected);
        let model = decode_model_payload(&old.data, Default::default()).unwrap();
        assert_eq!(
            encode_model_payload(&model, Default::default()).unwrap(),
            old.data
        );
        let new = fixture::imported(&f);
        assert_eq!(fixture::version(&new.data), 5);
        let mut stripped = decode_model_payload(&new.data, Default::default()).unwrap();
        for image in &mut stripped.images {
            image.texture.normal_statistics = None;
        }
        assert_eq!(
            encode_model_payload(&stripped, Default::default()).unwrap(),
            old.data
        );
        for version in 2u16..=4 {
            let mut downgraded = new.data.clone();
            downgraded[8..10].copy_from_slice(&version.to_le_bytes());
            assert!(decode_model_payload(&downgraded, Default::default()).is_err());
        }
    }
    let mut f = Fixture::new();
    f.json["materials"][1]
        .as_object_mut()
        .unwrap()
        .remove("normalTexture");
    let old = f.import(Default::default()).unwrap();
    let opt_in = fixture::imported(&f);
    assert_eq!(opt_in.data, old.data, "启用但未使用法线不产生新版本/新侧载");
}
#[test]
fn model_statistics_borrowed_preflight_budget_and_corruption_fail_closed() {
    let f = Fixture::new();
    let result = fixture::imported(&f);
    let data = &result.data;
    let payload = u64::from_le_bytes(data[18..26].try_into().unwrap());
    let model = decode_model_payload(data, Default::default()).unwrap();
    let m = &model
        .images
        .iter()
        .find_map(|i| i.texture.normal_statistics.as_ref())
        .unwrap()
        .mips[0];
    let peak =
        data.len() as u64 + payload + (8 * u64::from(m.width) * u64::from(m.height)).max(16) + 4096;
    assert!(decode_model_payload(
        data,
        ModelImportLimits {
            max_working_bytes: peak - 1,
            ..Default::default()
        }
    )
    .is_err());
    assert_eq!(
        decode_model_payload(
            data,
            ModelImportLimits {
                max_working_bytes: peak,
                ..Default::default()
            }
        )
        .unwrap(),
        model
    );
    let range = fixture::statistics_bank(data);
    let mut bad = data.clone();
    bad[range.end - 1] ^= 1;
    fixture::refresh(&mut bad);
    assert!(
        decode_model_payload(&bad, Default::default()).is_err(),
        "外层摘要正确仍须先拒绝内层统计损坏"
    );
    let mut unknown = data.clone();
    unknown[range.start + 7] = b'9';
    fixture::refresh(&mut unknown);
    assert!(decode_model_payload(&unknown, Default::default()).is_err());
    f.write();
    let old = f.import(Default::default()).unwrap();
    let importer = ModelImporter::new()
        .with_settings(fixture::settings())
        .with_limits(ModelImportLimits {
            max_output_bytes: old.data.len() as u64,
            ..Default::default()
        });
    let options = importer
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert!(
        importer
            .import_with_source_proof(&f.path, &options, Some(f.root.path()))
            .is_err(),
        "统计实际wire沿原output额度收费"
    );
}
#[test]
fn model_statistics_metadata_default_opt_in_and_unknown_are_canonical() {
    let importer = ModelImporter::new();
    assert_eq!(
        ModelImportSettings::default().normal_statistics,
        TextureNormalStatistics::Disabled
    );
    let defaults = importer
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert!(!defaults.metadata.contains_key("normal_statistics"));
    let mut options = ImportOptions::default();
    options
        .metadata
        .insert("normal_statistics".into(), "disabled".into());
    assert_eq!(
        importer.normalize_options(&options).unwrap().metadata,
        defaults.metadata
    );
    options
        .metadata
        .insert("normal_statistics".into(), "moments-v1".into());
    let normalized = importer.normalize_options(&options).unwrap().into_owned();
    assert_eq!(normalized.metadata["normal_statistics"], "moments-v1");
    assert_eq!(normalized.metadata["model_profile"], "static-uv01-v4");
    assert_eq!(
        importer.normalize_options(&normalized).unwrap().metadata,
        normalized.metadata
    );
    for invalid in ["", "MomentsV1", "moments-v2"] {
        options
            .metadata
            .insert("normal_statistics".into(), invalid.into());
        assert!(importer.normalize_options(&options).is_err());
    }
    let factory = ModelImporter::new().with_settings(fixture::settings());
    let mut override_off = ImportOptions::default();
    override_off
        .metadata
        .insert("normal_statistics".into(), "disabled".into());
    let fixed = factory
        .normalize_options(&override_off)
        .unwrap()
        .into_owned();
    assert_eq!(fixed.metadata["normal_statistics"], "disabled");
    assert_eq!(factory.normalize_options(&fixed).unwrap().as_ref(), &fixed);
    let f = Fixture::new();
    f.write();
    let output = factory
        .import_with_source_proof(&f.path, &fixed, Some(f.root.path()))
        .unwrap();
    let restored = decode_model_payload(&output.data, Default::default()).unwrap();
    assert!(restored
        .images
        .iter()
        .all(|image| image.texture.normal_statistics.is_none()));
}
