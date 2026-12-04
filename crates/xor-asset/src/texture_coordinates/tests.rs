//! 同一作者描述的继承、严格schema和实际.mat导入合同。
use super::*;
use crate::{AssetImporter, ImportOptions, MaterialImporter, MaterialPayload, MATERIAL_SCHEMA_V12};
#[test]
fn uv_coordinates_preserve_transform_order_bits_and_explicit_reset() {
    let t = TextureUvTransform {
        tex_coord: 1,
        offset: [0.25, -0.5],
        rotation: std::f32::consts::FRAC_PI_2,
        scale: [-2.0, 3.0],
    };
    t.validate().unwrap();
    let mapped = t.apply([0.5, 0.25]);
    assert!((mapped[0] + 0.5).abs() < 1e-6 && (mapped[1] + 1.5).abs() < 1e-6);
    let mut parent = MaterialTextureCoordinates {
        normal: Some(t),
        base_color: Some(t),
        ..Default::default()
    };
    parent.apply_overrides(MaterialTextureCoordinates {
        normal: Some(Default::default()),
        ..Default::default()
    });
    assert_eq!(parent.normal, Some(Default::default()));
    assert_eq!(parent.base_color, Some(t));
    assert_eq!(
        MaterialTextureCoordinates::from_slots(parent.slots()),
        parent
    );
    let negative_zero = TextureUvTransform {
        rotation: -0.0,
        ..Default::default()
    };
    assert!(!negative_zero.is_default());
    assert_ne!(
        negative_zero.bit_key(),
        TextureUvTransform::default().bit_key()
    );
    for invalid in [
        TextureUvTransform {
            tex_coord: 2,
            ..Default::default()
        },
        TextureUvTransform {
            scale: [f32::NAN, 1.0],
            ..Default::default()
        },
    ] {
        assert!(invalid.validate().is_err());
    }
    TextureUvTransform {
        scale: [0.0, -1.0],
        ..Default::default()
    }
    .validate()
    .unwrap();
}
#[test]
fn uv_material_schema_cook_keeps_none_reset_and_old_default_layout() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("uv.mat");
    let source = r#"schema = "xor-material/12"
name = "UV"
parent = "parent.mat"
[textures.coordinates.base_color]
tex_coord = 1
offset = [0.125, 0.25]
rotation = 0.5
scale = [-1.0, 2.0]
[textures.coordinates.normal]
tex_coord = 0
"#;
    std::fs::write(&path, source).unwrap();
    let (data, dependencies) = MaterialImporter::new()
        .import(&path, &ImportOptions::default())
        .unwrap();
    let p: MaterialPayload = serde_json::from_slice(&data).unwrap();
    assert_eq!(p.schema, MATERIAL_SCHEMA_V12);
    assert_eq!(p.textures.coordinates.normal, Some(Default::default()));
    assert_eq!(p.textures.coordinates.emissive, None);
    assert_eq!(dependencies.len(), 1, "UV不创建图片依赖");
    let mut invalid = p;
    invalid.schema = "xor-material/2".into();
    assert!(invalid.validate().is_err());
    let old = serde_json::to_value(MaterialPayload::default()).unwrap();
    assert!(old["textures"].get("coordinates").is_none());
    assert!(
        MaterialPayload::from_toml_str(&source.replace("tex_coord = 1", "tex_coord = 2")).is_err()
    );
}
