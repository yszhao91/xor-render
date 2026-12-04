//! 未支持作者语义/来源不可用都失败，不以空图片或identity节点掩盖。
use super::super::*;
use super::static_fixture::Fixture;
use serde_json::json;
#[test]
fn static_uv0_rejects_actual_uv_sampler_extension_animation_and_path_loss() {
    let base = Fixture::new().json;
    let mut invalid = Vec::new();
    let mut v = base.clone();
    v["materials"][1]["normalTexture"]["texCoord"] = json!(1);
    invalid.push(v);
    let mut v = base.clone();
    v["materials"][1]["normalTexture"]["extensions"] =
        json!({"UNSUPPORTED_texture_transform":{"offset":[0.5,0.0]}});
    invalid.push(v);
    // 合法sampler完整保存；缺少实际UV1和未知transform仍拒绝，不按sampler复制图片。
    let mut accepted = Fixture::opaque();
    accepted.json["samplers"] =
        json!([{"wrapS":33071,"wrapT":33648,"magFilter":9728,"minFilter":9986}]);
    accepted.json["textures"][0]["sampler"] = json!(0);
    let output = accepted.import(Default::default()).unwrap();
    assert_eq!(
        u16::from_le_bytes(output.data[8..10].try_into().unwrap()),
        3
    );
    let model = decode_model_payload(&output.data, Default::default()).unwrap();
    let descriptor = model
        .materials
        .iter()
        .find(|m| m.source_index == Some(1))
        .unwrap()
        .base_color_texture
        .as_ref()
        .unwrap()
        .sampler;
    assert_eq!(descriptor.codes(), [1, 2, 0, 4]);
    assert_eq!(model.images.len(), 3, "同图片仅按三种语义派生");
    let mut downgraded = output.data.clone();
    downgraded[8..10].copy_from_slice(&2u16.to_le_bytes());
    assert!(
        decode_model_payload(&downgraded, Default::default()).is_err(),
        "自定义采样不能伪装旧v2"
    );
    let defaults = Fixture::opaque().import(Default::default()).unwrap();
    assert_eq!(
        u16::from_le_bytes(defaults.data[8..10].try_into().unwrap()),
        2
    );
    let defaults = decode_model_payload(&defaults.data, Default::default()).unwrap();
    let reference = defaults
        .materials
        .iter()
        .flat_map(MaterialData::texture_references)
        .next()
        .unwrap();
    assert!(reference.sampler.is_default());
    assert!(
        serde_json::to_value(reference)
            .unwrap()
            .get("sampler")
            .is_none(),
        "默认字段不改变旧v2 metadata"
    );
    let mut v = base.clone();
    v["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"] = json!(1);
    invalid.push(v);
    let mut v = base.clone();
    v["nodes"][1]["matrix"] = json!([0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
    v["nodes"][1].as_object_mut().unwrap().remove("scale");
    invalid.push(v);
    let mut v = base.clone();
    v["animations"] = json!([{"channels":[{"sampler":0,"target":{"node":1,"path":"translation"}}],"samplers":[{"input":4,"output":0}]}]);
    invalid.push(v);
    let mut v = base.clone();
    v["images"][0]["uri"] = json!("https://example.invalid/a.png");
    invalid.push(v);
    let mut v = base.clone();
    v["images"][0]["mimeType"] = json!("image/jpeg");
    invalid.push(v);
    let mut v = base.clone();
    v["extensionsRequired"] = json!(["UNSUPPORTED_required"]);
    invalid.push(v);
    for document in invalid {
        let mut f = Fixture::new();
        f.json = document;
        assert!(f.import(Default::default()).is_err());
    }
    let fixture = Fixture::new();
    fixture.write();
    std::fs::remove_file(fixture.root.path().join("Textures/shared.png")).unwrap();
    let importer = ModelImporter::new();
    let options = importer
        .normalize_options(&ImportOptions::default())
        .unwrap()
        .into_owned();
    assert!(importer
        .import_with_source_proof(&fixture.path, &options, Some(fixture.root.path()))
        .is_err());
}
#[test]
fn static_uv0_scene_selection_settings_and_mesh_library_identity_are_explicit() {
    let mut f = Fixture::new();
    f.json.as_object_mut().unwrap().remove("scene");
    f.json["scenes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"nodes":[0]}));
    assert!(f.import(Default::default()).is_err());
    let model = decode_model_payload(
        &f.import(ModelImportSettings {
            scene_index: Some(1),
            ..Default::default()
        })
        .unwrap()
        .data,
        Default::default(),
    )
    .unwrap();
    assert_eq!(model.selected_scene, Some(1));
    f.json.as_object_mut().unwrap().remove("scenes");
    assert!(f.import(Default::default()).is_err());
    f.mesh_library();
    let model = decode_model_payload(
        &f.import(Default::default()).unwrap().data,
        Default::default(),
    )
    .unwrap();
    assert_eq!(model.meshes[0].vertices.positions[1], [1.0, 0.0, 0.0]);
    assert_eq!(model.meshes[0].source.node, None);
    for key in ["import_materials", "import_textures"] {
        let mut options = ImportOptions::default();
        options.metadata.insert(key.into(), "false".into());
        assert!(ModelImporter::new().normalize_options(&options).is_err());
    }
    let mut options = ImportOptions::default();
    options
        .metadata
        .insert("texture_format".into(), "bc7".into());
    options.compression_quality = Some(79);
    assert!(ModelImporter::new().normalize_options(&options).is_err());
}
