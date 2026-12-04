//! 新presence才Model9；借用损坏/容量拒绝不创建成功载荷，旧静态bytes不变。
use super::super::*;
use super::dynamic_fixture::Fixture;
use sha2::{Digest, Sha256};
#[test]
fn e79_skinning_model9_borrowed_validation_limits_and_legacy_bytes_are_strict() {
    let mut f = Fixture::new();
    f.animations();
    let imported = f.import().unwrap();
    let model = decode_model_payload(&imported.data, Default::default()).unwrap();
    assert_eq!(
        u16::from_le_bytes(imported.data[8..10].try_into().unwrap()),
        9
    );
    assert_eq!(
        encode_model_payload(&model, Default::default()).unwrap(),
        imported.data
    );
    let scene = model.dynamic_scene.as_ref().unwrap();
    let bank = encode_model_dynamic_scene(scene, Default::default()).unwrap();
    assert_eq!(
        encoded_model_dynamic_scene_byte_len(scene, Default::default()).unwrap(),
        bank.len() as u64
    );
    assert_eq!(
        decode_model_dynamic_scene(&bank, Default::default()).unwrap(),
        *scene
    );
    let probe = probe_model_dynamic_scene(&bank, Default::default()).unwrap();
    assert_eq!(
        (probe.node_count, probe.skin_count, probe.clip_count),
        (5, 1, 1)
    );
    let binding = model.meshes[0].skin_binding.as_ref().unwrap();
    let read_plan = plan_model_dynamic_scene(&bank, Default::default()).unwrap();
    assert_eq!(read_plan.probe(), probe);
    let mut names = Vec::new();
    read_plan.visit_clip_names(|n| names.push(n.to_owned()));
    assert_eq!(names, vec![String::new()]);
    read_plan
        .validate_skin_binding_rows(
            binding.skin,
            3,
            |i| binding.vertices[i],
            &binding.joint_bounds,
            |i| model.meshes[0].vertices.positions[i],
        )
        .unwrap();
    assert_eq!(read_plan.into_scene().unwrap(), *scene);
    assert_eq!(
        probe.decoded_bytes,
        model_dynamic_scene_working_bytes(scene).unwrap()
    );

    validate_model_skin_binding_positions(binding, scene, 3, |i| {
        model.meshes[0].vertices.positions[i]
    })
    .unwrap();
    let mut bad_binding = binding.clone();
    bad_binding.joint_bounds[0].as_mut().unwrap().max[0] = 0.5;
    assert!(
        validate_model_skin_binding(&bad_binding, scene, &model.meshes[0].vertices.positions)
            .is_err()
    );
    let json_len = u64::from_le_bytes(imported.data[10..18].try_into().unwrap()) as usize;
    let metadata: serde_json::Value =
        serde_json::from_slice(&imported.data[58..58 + json_len]).unwrap();
    let start = 58 + json_len + metadata["meshes"][0]["bank"]["offset"].as_u64().unwrap() as usize;
    let mut bad = imported.data.clone();
    bad[start + 56 + 4..start + 56 + 6].copy_from_slice(&65535u16.to_le_bytes());
    let digest = Sha256::digest(&bad[58..]);
    bad[26..58].copy_from_slice(&digest);
    assert!(validate_encoded_model_payload(&bad, Default::default()).is_err());
    let mut old_version = imported.data.clone();
    old_version[8..10].copy_from_slice(&8u16.to_le_bytes());
    assert!(validate_encoded_model_payload(&old_version, Default::default()).is_err());
    let mut limits = ModelImportLimits {
        max_output_bytes: imported.data.len() as u64,
        ..Default::default()
    };
    validate_encoded_model_payload(&imported.data, limits).unwrap();
    limits.max_output_bytes -= 1;
    assert!(validate_encoded_model_payload(&imported.data, limits).is_err());
    let mut dynamic_limits = ModelImportLimits {
        max_records: 1,
        ..Default::default()
    };
    assert!(probe_model_dynamic_scene(&bank, dynamic_limits).is_err());
    dynamic_limits.max_records = 65536;
    dynamic_limits.max_working_bytes = bank.len() as u64;
    assert!(probe_model_dynamic_scene(&bank, dynamic_limits).is_err());
    let static_model = super::fixture::Source::triangle()
        .import(&Default::default())
        .unwrap();
    let old = encode_model_payload(&static_model, Default::default()).unwrap();
    assert_eq!(&old[8..10], &2u16.to_le_bytes());
    assert!(static_model.dynamic_scene.is_none());
    let jl = u64::from_le_bytes(old[10..18].try_into().unwrap()) as usize;
    let meta: serde_json::Value = serde_json::from_slice(&old[58..58 + jl]).unwrap();
    assert!(meta.get("dynamic_scene").is_none());
    assert!(meta["meshes"][0].get("skin_binding").is_none());
    assert_eq!(
        encode_model_payload(
            &decode_model_payload(&old, Default::default()).unwrap(),
            Default::default()
        )
        .unwrap(),
        old
    );
    let mut malformed = scene.clone();
    malformed.clips[0].samplers[0].times[1] = 0.;
    assert!(validate_model_dynamic_scene(&malformed, Default::default()).is_err());
    malformed = scene.clone();
    malformed.clips[0].samplers[2].values = ModelAnimationValues::Vec3(vec![[0.; 3]; 2]);
    assert!(encode_model_dynamic_scene(&malformed, Default::default()).is_err());
}
