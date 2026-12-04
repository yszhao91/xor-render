//! XMT/Cook DTO只在原映射边界投影一次，实例继承与明确重置沿原材质库。
use super::*;
use crate::production::{CompiledMaterialLibrary, RenderAssetSnapshot, RenderMaterialSurface};
use xor_asset::{MaterialMaskCoverage as Coverage, MATERIAL_SCHEMA_V12};

fn source(parameters: &str, parent: Option<&str>) -> MaterialPayload {
    let parent = parent.map_or(String::new(), |p| format!("parent='{p}'\n"));
    let source = format!("schema='{MATERIAL_SCHEMA_V12}'\n{parent}[parameters]\n{parameters}\n");
    let authored = MaterialPayload::from_source_str(&source).unwrap();
    // Importer正式Cook就是同一DTO的JSON；资产侧另以真实Importer/冷暖缓存核对字节。
    let cooked = serde_json::to_vec(&authored).unwrap();
    serde_json::from_slice(&cooked).unwrap()
}

#[test]
fn raster_payload_mapping_preserves_base_inheritance_and_explicit_resets() {
    let payload = source(
        "double_sided=true\nalpha_mode='MASK'\nmask_coverage='area_hash'",
        None,
    );
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("base", 1, &payload, str::to_string).unwrap()
    else {
        panic!("无父作者应生成基础材质");
    };
    assert!(base.surface.double_sided);
    assert_eq!(base.surface.mask_coverage, Coverage::AreaHash);
    let mut instances = Vec::new();
    for (key, parameters, double_sided, coverage) in [
        ("inherit", "", None, None),
        (
            "reset",
            "double_sided=false\nmask_coverage='hard_cutoff'",
            Some(false),
            Some(Coverage::HardCutoff),
        ),
    ] {
        let payload = source(parameters, Some("base"));
        let ImportedRenderMaterial::Instance(instance) =
            material_from_payload(key, 2, &payload, str::to_string).unwrap()
        else {
            panic!("有父作者应生成实例");
        };
        assert_eq!(instance.overrides.double_sided, double_sided);
        assert_eq!(instance.overrides.mask_coverage, coverage);
        instances.push(instance);
    }
    let library = CompiledMaterialLibrary::compile(&RenderAssetSnapshot {
        materials: vec![base],
        material_instances: instances,
        ..Default::default()
    });
    assert!(library.issues().is_empty(), "{:?}", library.issues());
    for (key, double_sided, coverage) in [
        ("base", true, Coverage::AreaHash),
        ("inherit", true, Coverage::AreaHash),
        ("reset", false, Coverage::HardCutoff),
    ] {
        let material = library.get(key).unwrap();
        assert_eq!(material.surface.double_sided, double_sided);
        assert_eq!(material.surface.mask_coverage, coverage);
    }
}

#[test]
fn current_raster_absence_keeps_surface_and_instance_defaults() {
    let payload = MaterialPayload::from_source_str("schema='xor-material/12'\n").unwrap();
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("legacy", 1, &payload, str::to_string).unwrap()
    else {
        panic!("当前基础材质应保持默认映射");
    };
    assert_eq!(base.surface, RenderMaterialSurface::default());
    let payload = MaterialPayload {
        parent: Some("legacy".into()),
        ..payload
    };
    let ImportedRenderMaterial::Instance(child) =
        material_from_payload("child", 2, &payload, str::to_string).unwrap()
    else {
        panic!("当前实例应保持继承映射");
    };
    assert_eq!(child.overrides.double_sided, None);
    assert_eq!(child.overrides.mask_coverage, None);
}
