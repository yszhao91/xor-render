//! 真层继承、旧序列化与三槽借用目录合同，不以删除dormant引用伪造成功。
use super::*;
use crate::production::{CompiledMaterialLibrary, RenderAssetSnapshot};
use xor_asset::{ClearcoatParameterOverrides, ClearcoatParameters, MaterialClearcoatTextures};

#[test]
fn clearcoat_ir_preserves_old_serde_borrowed_slots_and_signed_layer_overrides() {
    let old = RenderMaterialSurface::default();
    let json = serde_json::to_string(&old).unwrap();
    assert!(!json.contains("clearcoat"));
    assert_eq!(
        serde_json::from_str::<RenderMaterialSurface>(&json).unwrap(),
        old
    );
    let mut textures = RenderMaterialTextures {
        normal: Some("base-n".into()),
        clearcoat: Some(MaterialClearcoatTextures {
            factor: Some("coat-c".into()),
            roughness: Some("coat-r".into()),
            normal: Some("coat-n".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(
        textures.texture_name_slots(),
        [
            None,
            Some("base-n"),
            None,
            None,
            None,
            Some("coat-c"),
            Some("coat-r"),
            Some("coat-n"),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(
        textures.texture_keys().collect::<Vec<_>>(),
        ["base-n", "coat-c", "coat-r", "coat-n"]
    );
    textures.clearcoat.as_mut().unwrap().coordinates.normal = Some(xor_asset::TextureUvTransform {
        tex_coord: 1,
        ..Default::default()
    });
    assert!(textures.used_uv1());
    let base = RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: "base".into(),
        label: "base".into(),
        revision: 1,
        surface: RenderMaterialSurface {
            clearcoat: Some(ClearcoatParameters {
                factor: 0.75,
                roughness: 0.2,
                normal_scale: -3.0,
            }),
            ..Default::default()
        },
        textures,
    };
    let child = RenderMaterialInstanceAsset {
        key: "child".into(),
        label: "child".into(),
        revision: 2,
        parent: "base".into(),
        overrides: RenderMaterialOverrides {
            clearcoat: Some(ClearcoatParameterOverrides {
                factor: Some(-0.0),
                normal_scale: Some(0.0),
                ..Default::default()
            }),
            ..Default::default()
        },
    };
    let library = CompiledMaterialLibrary::compile(&RenderAssetSnapshot {
        materials: vec![base.clone()],
        material_instances: vec![child],
        ..Default::default()
    });
    assert!(library.issues().is_empty());
    let resolved = library.get("child").unwrap();
    let coat = resolved.surface.clearcoat.unwrap();
    assert_eq!(coat.factor.to_bits(), (-0.0f32).to_bits());
    assert_eq!(coat.normal_scale, 0.0);
    assert_eq!(coat.roughness, 0.2);
    assert_eq!(resolved.textures, base.textures);
    let mut invalid = base.surface;
    invalid.unlit = true;
    assert_eq!(
        invalid.validate(),
        Err(RenderMaterialValidationError::ClearcoatWithUnlit)
    );
    invalid.unlit = false;
    invalid.clearcoat.as_mut().unwrap().factor = 1.01;
    assert!(invalid.validate().is_err());
    invalid.clearcoat.as_mut().unwrap().factor = 0.5;
    for scale in [f32::NAN, f32::INFINITY] {
        invalid.clearcoat.as_mut().unwrap().normal_scale = scale;
        assert!(invalid.validate().is_err());
    }
}
