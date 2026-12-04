//! 真.mat同入口验证作者域、依赖/三用途与原子覆写；不复刻Shader公式。
use super::*;
use crate::{AssetImporter, ImportOptions, TextureMipRecipe as R};
#[test]
fn e80_surface_mat7_author_domains_inheritance_and_role_projection_are_atomic() {
    let text = r#"schema="xor-material/12"
name="Fabric Brush"
parent="Assets/base.mat"
[parameters.anisotropy]
strength=0.8
rotation=-7.0
[parameters.sheen]
color=[0.1,0.2,1.0]
roughness=0.0
[textures.anisotropy]
texture="Assets/shared.png"
[textures.anisotropy.coordinates.texture]
tex_coord=1
offset=[0.125,-0.0]
rotation=0.5
scale=[-2.0,0.0]
[textures.sheen]
color="Assets/shared.png"
roughness="Assets/shared.png"
"#;
    let payload = MaterialPayload::from_toml_str(text).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("surface.mat");
    std::fs::write(&path, text).unwrap();
    let (wire, dependencies) = crate::MaterialImporter::new()
        .import(&path, &ImportOptions::default())
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<MaterialPayload>(&wire).unwrap(),
        payload
    );
    assert_eq!(dependencies.len(), 4);
    let roles = payload
        .textures
        .role_dependencies(crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent,
        })
        .collect::<Vec<_>>();
    assert_eq!(roles.len(), 3);
    assert_eq!(roles[0], ("Assets/shared.png", R::LinearData));
    assert_eq!(
        roles[1].1,
        R::Color {
            alpha: crate::TextureAlphaFilter::Independent
        }
    );
    assert_eq!(roles[2], roles[0]);
    let mut p = crate::AnisotropyParameters {
        strength: 0.8,
        rotation: -7.0,
    };
    crate::AnisotropyParameterOverrides {
        strength: Some(0.0),
        rotation: None,
    }
    .apply_to(&mut p)
    .unwrap();
    assert_eq!(
        p,
        crate::AnisotropyParameters {
            strength: 0.0,
            rotation: -7.0
        }
    );
    let before = p;
    assert!(crate::AnisotropyParameterOverrides {
        strength: Some(2.0),
        rotation: Some(1.0)
    }
    .apply_to(&mut p)
    .is_err());
    assert_eq!(p, before);
    let mut sheen = crate::SheenParameters {
        color: [0.1; 3],
        roughness: 0.8,
    };
    crate::SheenParameterOverrides {
        color: Some([0.0; 3]),
        roughness: None,
    }
    .apply_to(&mut sheen)
    .unwrap();
    assert_eq!(
        sheen,
        crate::SheenParameters {
            color: [0.0; 3],
            roughness: 0.8
        }
    );
    let before = sheen;
    assert!(crate::SheenParameterOverrides {
        color: Some([1.1; 3]),
        roughness: Some(0.0)
    }
    .apply_to(&mut sheen)
    .is_err());
    assert_eq!(sheen, before);
    let mut uv = payload.textures.anisotropy.as_ref().unwrap().coordinates;
    uv.apply_overrides(&crate::AnisotropyTextureCoordinates {
        texture: Some(Default::default()),
    });
    assert_eq!(uv.resolved(), [crate::TextureUvTransform::default()]);
    let mut sampler = crate::SheenTextureSamplers::from_slots([Some(Default::default()), None]);
    sampler.apply_overrides(&crate::SheenTextureSamplers::from_slots([
        None,
        Some(Default::default()),
    ]));
    assert_eq!(
        sampler.resolved(),
        [crate::TextureSamplerDescriptor::default(); 2]
    );
    for bad in [
        text.replace("strength=0.8", "strength=1.000000001"),
        text.replace("rotation=-7.0", "rotation=1e100"),
        text.replace("color=[0.1,0.2,1.0]", "color=[0.1,0.2,1.000000001]"),
        text.replace("roughness=0.0", "roughness=-1e-30"),
        text.replace("tex_coord=1", "tex_coord=2"),
        text.replace("Assets/shared.png", " "),
        text.replace("xor-material/12", "xor-material/6"),
        text.replace("parent=", "[parameters]\nunlit=true\nparent="),
    ] {
        assert!(MaterialPayload::from_toml_str(&bad).is_err());
    }
    let mut conflict = payload.clone();
    conflict.parameters.unlit = Some(true);
    assert!(conflict.validate().is_err());
    let old = MaterialPayload::default();
    let json = serde_json::to_value(&old).unwrap();
    assert!(json["parameters"].get("anisotropy").is_none());
    assert!(json["textures"].get("sheen").is_none());
    assert_eq!(
        serde_json::from_value::<MaterialPayload>(json).unwrap(),
        old
    );
    let reset = MaterialPayload::from_toml_str(
        "schema='xor-material/12'\n[parameters.anisotropy]\n[parameters.sheen]",
    )
    .unwrap();
    assert!(reset.parameters.anisotropy.is_some() && reset.parameters.sheen.is_some());
}
