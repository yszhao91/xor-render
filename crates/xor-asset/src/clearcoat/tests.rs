use super::*;
use crate::{MaterialPayload, TextureMipRecipe as R, TextureUvTransform, MATERIAL_SCHEMA_V12};

#[test]
fn clearcoat_payload_preserves_legacy_and_three_slot_overrides() {
    let mut p = MaterialPayload::from_toml_str(
        r#"
schema="xor-material/12"
[parameters.clearcoat]
factor=0.8
roughness=0.0
normal_scale=-2.0
[textures.clearcoat]
factor="Assets/shared.png"
roughness="Assets/shared.png"
normal="Assets/normal.png"
[textures.clearcoat.coordinates.normal]
tex_coord=1
offset=[0.2,0.3]
rotation=0.1
scale=[-1.0,0.0]
"#,
    )
    .unwrap();
    assert_eq!(p.schema, MATERIAL_SCHEMA_V12);
    let roles: Vec<_> = p
        .textures
        .role_dependencies(crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent,
        })
        .collect();
    assert_eq!(roles.len(), 3);
    assert_eq!(roles[0], ("Assets/shared.png", R::LinearData));
    assert_eq!(roles[1], roles[0]);
    assert!(matches!(roles[2].1, R::TangentNormal { .. }));
    assert_eq!(p.textures.dependencies().count(), 3);
    let bytes = serde_json::to_vec(&p).unwrap();
    assert_eq!(
        serde_json::from_slice::<MaterialPayload>(&bytes).unwrap(),
        p
    );
    let mut value = ClearcoatParameters {
        factor: 0.8,
        roughness: 0.4,
        normal_scale: -2.0,
    };
    ClearcoatParameterOverrides {
        factor: Some(0.0),
        ..Default::default()
    }
    .apply_to(&mut value)
    .unwrap();
    assert_eq!(
        value,
        ClearcoatParameters {
            factor: 0.0,
            roughness: 0.4,
            normal_scale: -2.0
        }
    );
    let before = value;
    assert!(ClearcoatParameterOverrides {
        roughness: Some(f32::NAN),
        ..Default::default()
    }
    .apply_to(&mut value)
    .is_err());
    assert_eq!(value, before);
    for scale in [-f32::MAX, -0.0, 0.0, f32::MAX] {
        ClearcoatParameters {
            normal_scale: scale,
            ..Default::default()
        }
        .validate()
        .unwrap();
    }
    p.textures
        .clearcoat
        .as_mut()
        .unwrap()
        .coordinates
        .apply_overrides(&ClearcoatTextureCoordinates {
            normal: Some(TextureUvTransform::default()),
            ..Default::default()
        });
    assert_eq!(
        p.textures
            .clearcoat
            .as_ref()
            .unwrap()
            .coordinates
            .resolved()[2],
        TextureUvTransform::default()
    );
    assert_eq!(
        p.textures.clearcoat.as_ref().unwrap().coordinates.normal,
        Some(TextureUvTransform::default())
    );
    p.textures.clearcoat.as_mut().unwrap().normal = Some(String::new());
    assert!(p.validate().is_err());
    p.textures.clearcoat.as_mut().unwrap().normal = Some("Assets/normal.png".into());
    p.schema = "xor-material/3".into();
    assert!(p.validate().is_err());
    assert!(MaterialPayload::from_toml_str(
        "schema=\"xor-material/12\"\n[parameters.clearcoat]\nunknown=1"
    )
    .is_err());
}
