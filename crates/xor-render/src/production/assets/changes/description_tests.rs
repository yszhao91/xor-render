//! 通过原资产Reader/Mapper建立描述，按独立wire叶逐项验证完整变更分类。
use super::*;
use serde_json::{Value, json};

#[path = "description_tests/parameters.rs"]
mod parameters;
#[path = "description_tests/textures.rs"]
mod textures;

fn source(
    baseline: &RenderAssetSnapshot,
    parameters: Value,
    textures: Value,
    instance: bool,
) -> RenderAssetSnapshot {
    // 只改变作者描述；与原快照共享真实纹理/网格owner，不能新建Arc伪造图像更新。
    let mut assets = baseline.clone();
    let payload = xor_asset::MaterialPayload {
        name: "材质".into(),
        parameters: serde_json::from_value(parameters).unwrap(),
        textures: serde_json::from_value(textures).unwrap(),
        parent: instance.then(|| "material".into()),
        ..Default::default()
    };
    payload.validate().unwrap();
    match material_from_payload(
        if instance { "instance" } else { "material" },
        1,
        &payload,
        str::to_owned,
    )
    .unwrap()
    {
        ImportedRenderMaterial::Material(material) => assets.materials[0] = material,
        ImportedRenderMaterial::Instance(material) => assets.material_instances[0] = material,
    }
    let resolved = CompiledMaterialLibrary::compile(&assets);
    assert!(resolved.issues().is_empty(), "{:?}", resolved.issues());
    assets
}

fn assert_change(old: &RenderAssetSnapshot, next: &RenderAssetSnapshot, path: &str) {
    assert_eq!(old.materials[0].revision, next.materials[0].revision);
    assert_eq!(
        old.material_instances[0].revision,
        next.material_instances[0].revision
    );
    assert!(
        Arc::ptr_eq(
            &old.textures[0].mips[0].rgba8,
            &next.textures[0].mips[0].rgba8
        ),
        "{path}: 材质夹具不得改变纹理载荷owner"
    );
    let changes = old.render_asset_changes(next);
    assert!(!changes.is_empty(), "{path}");
    assert!(changes.requires_scene_rebuild(), "{path}");
    assert!(changes.changes_shadow_inputs(), "{path}");
    assert!(!changes.changes_shadow_textures(), "{path}");
    assert!(!changes.environments, "{path}");
    assert!(old.render_asset_changes(&old.clone()).is_empty());
    assert!(next.render_asset_changes(&next.clone()).is_empty());
}

fn leaves(value: &Value, prefix: &str, paths: &mut Vec<String>) {
    match value {
        Value::Object(values) => {
            for (key, value) in values {
                leaves(value, &format!("{prefix}/{key}"), paths);
            }
        }
        Value::Array(values) => {
            for (index, value) in values.iter().enumerate() {
                leaves(value, &format!("{prefix}/{index}"), paths);
            }
        }
        _ => paths.push(prefix.into()),
    }
}
