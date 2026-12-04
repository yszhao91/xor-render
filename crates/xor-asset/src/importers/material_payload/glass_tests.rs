//! 三用途不新增第四角色，作者覆盖/距离presence严格且失败原子。
use super::*;
use crate::{
    TextureMipRecipe, VolumeAttenuationDistance, VolumeParameterOverrides, VolumeParameters,
};
#[test]
fn e78_glass_material6_inheritance_author_domains_and_twelve_roles_are_complete() {
    let text = r#"schema="xor-material/12"
name="Glass"
[parameters.transmission]
factor=0.0
[parameters.volume]
thickness=0.0
attenuation_distance="infinite"
attenuation_color=[1.0,0.5,0.0]
[textures]
base_color="same.png"
normal="same.png"
metallic_roughness="same.png"
occlusion="same.png"
emissive="same.png"
[textures.clearcoat]
factor="same.png"
roughness="same.png"
normal="same.png"
[textures.specular]
factor="same.png"
color="same.png"
[textures.transmission]
factor="same.png"
[textures.transmission.coordinates.factor]
tex_coord=1
offset=[0.0,-0.0]
rotation=0.5
scale=[-2.0,0.0]
[textures.volume]
thickness="same.png"
"#;
    let p = MaterialPayload::from_toml_str(text).unwrap();
    assert_eq!(p.textures.dependencies().count(), 12);
    let roles = p
        .textures
        .role_dependencies(crate::TextureMipRecipe::Color {
            alpha: crate::TextureAlphaFilter::Independent,
        })
        .collect::<Vec<_>>();
    assert_eq!(roles.len(), 12);
    assert_eq!(roles[10].1, TextureMipRecipe::LinearData);
    assert_eq!(roles[11].1, roles[10].1);
    let keys = roles
        .iter()
        .map(|(_, r)| r.metadata_value().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys.len(), 3);
    assert_eq!(p.parameters.transmission.unwrap().factor, Some(0.0));
    assert_eq!(
        p.parameters.volume.unwrap().attenuation_distance,
        Some(VolumeAttenuationDistance::Infinite)
    );
    let mut target = VolumeParameters {
        thickness: 2.0,
        attenuation_distance: VolumeAttenuationDistance::Finite(3.0),
        ..Default::default()
    };
    VolumeParameterOverrides {
        attenuation_distance: Some(VolumeAttenuationDistance::Infinite),
        ..Default::default()
    }
    .apply_to(&mut target)
    .unwrap();
    assert_eq!(target.thickness, 2.0);
    assert_eq!(
        target.attenuation_distance,
        VolumeAttenuationDistance::Infinite
    );
    let before = target;
    assert!(VolumeParameterOverrides {
        thickness: Some(-1.0),
        ..Default::default()
    }
    .apply_to(&mut target)
    .is_err());
    assert_eq!(target, before);
    for bad in ["0.99999999999999999e100", "-1e-30"] {
        let source = text.replace("thickness=0.0", &format!("thickness={bad}"));
        assert!(MaterialPayload::from_toml_str(&source).is_err());
    }
    assert!(
        MaterialPayload::from_toml_str(&text.replace("factor=0.0", "factor=1.000000001")).is_err()
    );
    for bad in ["0.0", "1e-100", "-1.0", "\"Infinity\"", "\"Infinite\""] {
        assert!(MaterialPayload::from_toml_str(&text.replace("\"infinite\"", bad)).is_err());
    }
    for old in ["xor-material/1", "xor-material/4", "xor-material/5"] {
        assert!(MaterialPayload::from_toml_str(&text.replace(MATERIAL_SCHEMA_V12, old)).is_err());
    }
    let mut unlit = p.clone();
    unlit.parameters.unlit = Some(true);
    assert!(unlit.validate().is_err());
    let wire = serde_json::to_vec(&p).unwrap();
    let read: MaterialPayload = serde_json::from_slice(&wire).unwrap();
    assert_eq!(read, p);
    read.validate().unwrap();
    let legacy = MaterialPayload::default();
    let value = serde_json::to_value(&legacy).unwrap();
    assert!(value["parameters"].get("transmission").is_none());
    assert!(value["parameters"].get("volume").is_none());
    assert!(value["textures"].get("transmission").is_none());
    assert!(value["textures"].get("volume").is_none());
    let old = serde_json::to_vec(&legacy).unwrap();
    assert_eq!(
        serde_json::to_vec(&serde_json::from_slice::<MaterialPayload>(&old).unwrap()).unwrap(),
        old
    );
    let empty = MaterialPayload::from_toml_str(
        "schema=\"xor-material/12\"\nname=\"Inert\"\n[parameters.volume]\n",
    )
    .unwrap();
    assert!(empty.parameters.volume.is_some());
    assert!(empty.parameters.transmission.is_none());
}
