//! 文本/继承/角色/非法作者值的组合合同；不把GPU能力归入纯资产测试。
use super::*;
use crate::{MaterialPayload, TextureMipRecipe as R, TextureUvTransform, MATERIAL_SCHEMA_V12};

#[test]
fn e77_specular_material_schema5_ranges_inheritance_and_texture_roles_are_strict() {
    let source = r#"
schema="xor-material/12"
[parameters]
ior=0.0
[parameters.specular]
factor=0.25
color=[2.0,0.0,3.0]
[parameters.clearcoat]
factor=0.7
[textures]
base_color="Assets/shared.png"
[textures.specular]
factor="Assets/shared.png"
color="Assets/shared.png"
[textures.specular.coordinates.factor]
tex_coord=1
rotation=0.5
scale=[-2.0,0.0]
"#;
    let mut payload = MaterialPayload::from_toml_str(source).unwrap();
    assert_eq!(payload.schema, MATERIAL_SCHEMA_V12);
    assert_eq!(payload.parameters.ior, Some(0.0));
    let roles = payload
        .textures
        .role_dependencies(crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent,
        })
        .collect::<Vec<_>>();
    assert_eq!(roles.len(), 3);
    assert_eq!(roles[1], ("Assets/shared.png", R::LinearData));
    assert_eq!(roles[0], roles[2]);
    let bytes = serde_json::to_vec(&payload).unwrap();
    assert_eq!(
        serde_json::from_slice::<MaterialPayload>(&bytes).unwrap(),
        payload
    );
    let mut p = SpecularParameters {
        factor: 0.25,
        color: [2.0, 0.0, 3.0],
    };
    SpecularParameterOverrides {
        factor: Some(0.0),
        ..Default::default()
    }
    .apply_to(&mut p)
    .unwrap();
    assert_eq!(p.factor, 0.0);
    assert_eq!(p.color, [2.0, 0.0, 3.0]);
    let before = p;
    assert!(SpecularParameterOverrides {
        color: Some([-1.0, 0.0, 0.0]),
        ..Default::default()
    }
    .apply_to(&mut p)
    .is_err());
    assert_eq!(p, before);
    let coordinates = &mut payload.textures.specular.as_mut().unwrap().coordinates;
    coordinates.apply_overrides(&SpecularTextureCoordinates {
        factor: Some(TextureUvTransform::default()),
        ..Default::default()
    });
    assert_eq!(coordinates.factor, Some(TextureUvTransform::default()));
    for value in [0.0, -0.0, 1.0, 1.5, f32::MAX] {
        validate_material_ior(value).unwrap();
    }
    for value in [-1.0, 0.5, f32::INFINITY, f32::NAN] {
        assert!(validate_material_ior(value).is_err());
    }
    for invalid in [
        source.replace("ior=0.0", "ior=0.999999999"),
        source.replace("factor=0.25", "factor=1.000000001"),
        source.replace("color=[2.0,0.0,3.0]", "color=[2.0,-0.000000001,3.0]"),
        source.replace("ior=0.0", "ior=1e100"),
        source.replace("xor-material/12", "xor-material/4"),
        source.replace("ior=0.0", "ior=0.0\nunlit=true"),
    ] {
        assert!(MaterialPayload::from_toml_str(&invalid).is_err());
    }
    payload.textures.specular.as_mut().unwrap().factor = Some(String::new());
    assert!(payload.validate().is_err());
}
