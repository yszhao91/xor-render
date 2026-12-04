//! 真.mat映射/继承/12槽/严格新层门；不复制GPU公式，不截掉非法作者值。
use super::*;
use crate::production::{
    material_from_payload, CompiledMaterialLibrary, ImportedRenderMaterial, RenderAssetSnapshot,
};
#[test]
fn e78_glass_ir_mapping_inheritance_and_twelve_slots_preserve_presence() {
    let old = RenderMaterialSurface::default();
    let json = serde_json::to_string(&old).unwrap();
    assert!(!json.contains("transmission") && !json.contains("volume"));
    let payload = xor_asset::MaterialPayload::from_toml_str(
        r#"
schema = "xor-material/12"
name = "base"
[parameters.transmission]
factor = 0.8
[parameters.volume]
thickness = 2.0
attenuation_distance = 3.0
attenuation_color = [0.5,0.75,1.0]
[textures.transmission]
factor = "shared.png"
[textures.volume]
thickness = "shared.png"
[textures.volume.samplers.thickness]
wrap_s = "mirror_repeat"
[textures.volume.coordinates.thickness]
tex_coord = 1
"#,
    )
    .unwrap();
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("base", 1, &payload, |p| format!("asset:{p}")).unwrap()
    else {
        panic!()
    };
    base.validate().unwrap();
    assert!(base.textures.used_uv1());
    assert_eq!(base.textures.texture_name_slots().len(), 15);
    assert_eq!(
        &base.textures.texture_name_slots()[10..12],
        [Some("asset:shared.png"), Some("asset:shared.png")]
    );
    let child = xor_asset::MaterialPayload::from_toml_str(
        r#"
schema = "xor-material/12"
name = "child"
parent = "base"
[parameters.transmission]
factor = 0.0
[parameters.volume]
attenuation_distance = "infinite"
[textures.volume.coordinates.thickness]
tex_coord = 0
"#,
    )
    .unwrap();
    let ImportedRenderMaterial::Instance(child) =
        material_from_payload("child", 2, &child, str::to_string).unwrap()
    else {
        panic!()
    };
    let library = CompiledMaterialLibrary::compile(&RenderAssetSnapshot {
        materials: vec![base.clone()],
        material_instances: vec![child],
        ..Default::default()
    });
    assert!(library.issues().is_empty());
    let result = library.get("child").unwrap();
    assert_eq!(result.surface.transmission.unwrap().factor, 0.0);
    let volume = result.surface.volume.unwrap();
    assert_eq!(volume.thickness, 2.0);
    assert_eq!(
        volume.attenuation_distance,
        xor_asset::VolumeAttenuationDistance::Infinite
    );
    assert_eq!(volume.attenuation_color, [0.5, 0.75, 1.0]);
    assert_eq!(result.surface.alpha_mode, RenderAlphaMode::Opaque);
    let textures = result.textures.volume.as_ref().unwrap();
    assert_eq!(
        textures.thickness,
        base.textures.volume.as_ref().unwrap().thickness
    );
    assert_eq!(
        textures.coordinates.thickness.unwrap().tex_coord,
        0,
        "Some(default)UV重置不继承UV1"
    );
    assert_eq!(
        textures.samplers.thickness.unwrap().wrap_s,
        xor_asset::TextureAddressMode::MirrorRepeat
    );
    let mut invalid = payload;
    invalid.parameters.transmission.as_mut().unwrap().factor = Some(1.5);
    let error = material_from_payload("bad", 3, &invalid, str::to_string).unwrap_err();
    assert!(error.to_string().contains("factor"), "{error}");
    assert_eq!(
        invalid.parameters.transmission.as_ref().unwrap().factor,
        Some(1.5),
        "mapper必须拒绝非法factor，不能clamp作者值伪成成功"
    );
    let mut unlit = base;
    unlit.surface.unlit = true;
    assert_eq!(
        unlit.validate().unwrap_err(),
        RenderMaterialValidationError::GlassWithUnlit
    );
    let inert = RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: "inert".into(),
        label: "inert".into(),
        revision: 1,
        surface: RenderMaterialSurface {
            volume: Some(Default::default()),
            ..Default::default()
        },
        textures: Default::default(),
    };
    inert.validate().unwrap();
}
