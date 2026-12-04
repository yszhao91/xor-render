//! .mat7经原转换/继承到完整IR；非法后代不会污染已解析父材料。
use crate::production::*;
use xor_asset::MaterialPayload;

#[test]
fn e80_surface_ir_mat_inheritance_resets_and_invalid_children_are_isolated() {
    let text = r#"schema="xor-material/12"
name="织物"
[parameters.anisotropy]
strength=0.8
rotation=-7.0
[parameters.sheen]
color=[0.1,0.2,1.0]
roughness=0.7
[textures.anisotropy]
texture="Assets/data.png"
[textures.anisotropy.coordinates.texture]
tex_coord=1
scale=[-2.0,0.0]
[textures.sheen]
color="Assets/color.png"
roughness="Assets/data.png"
"#;
    let payload = MaterialPayload::from_toml_str(text).unwrap();
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("base", 3, &payload, |path| format!("resolved:{path}")).unwrap()
    else {
        panic!("原基础材质入口");
    };
    base.validate().unwrap();
    assert_eq!(base.surface.anisotropy.unwrap().rotation, -7.0);
    assert_eq!(base.surface.sheen.unwrap().roughness, 0.7);
    assert!(base.textures.used_uv1());
    assert_eq!(&base.textures.texture_name_slots()[..12], &[None; 12]);
    assert_eq!(
        &base.textures.texture_name_slots()[12..],
        &[
            Some("resolved:Assets/data.png"),
            Some("resolved:Assets/color.png"),
            Some("resolved:Assets/data.png"),
        ]
    );
    let child = MaterialPayload::from_toml_str(
        r#"schema="xor-material/12"
name="明确关闭"
parent="base"
[parameters.anisotropy]
strength=-0.0
[parameters.sheen]
color=[0.0,0.0,0.0]
[textures.anisotropy.coordinates.texture]
tex_coord=0
offset=[0.0,0.0]
rotation=0.0
scale=[1.0,1.0]
"#,
    )
    .unwrap();
    let ImportedRenderMaterial::Instance(child) =
        material_from_payload("child", 4, &child, str::to_string).unwrap()
    else {
        panic!("原实例入口");
    };
    let mut invalid = child.clone();
    invalid.key = "bad".into();
    invalid.overrides.sheen.as_mut().unwrap().color = Some([1.1, 0.0, 0.0]);
    let assets = RenderAssetSnapshot {
        materials: vec![base.clone()],
        material_instances: vec![child, invalid],
        ..Default::default()
    };
    let library = CompiledMaterialLibrary::compile(&assets);
    assert_eq!(library.issues().len(), 1);
    assert!(library.get("bad").is_none());
    let parent = library.get("base").unwrap();
    assert_eq!(parent.surface, base.surface);
    assert_eq!(parent.textures, base.textures);
    let child = library.get("child").unwrap();
    assert_eq!(
        child.surface.anisotropy.unwrap().strength.to_bits(),
        (-0.0f32).to_bits()
    );
    assert_eq!(child.surface.anisotropy.unwrap().rotation, -7.0);
    assert_eq!(child.surface.sheen.unwrap().color, [0.0; 3]);
    assert_eq!(child.surface.sheen.unwrap().roughness, 0.7);
    assert_eq!(
        child.textures.anisotropy.as_ref().unwrap().texture,
        base.textures.anisotropy.as_ref().unwrap().texture
    );
    assert_eq!(
        child
            .textures
            .anisotropy
            .as_ref()
            .unwrap()
            .coordinates
            .texture,
        Some(Default::default())
    );
    assert!(!child.textures.used_uv1());
    let mut unlit = child.surface.clone();
    unlit.unlit = true;
    assert_eq!(
        unlit.validate_surface_layers(&child.textures),
        Err(RenderMaterialValidationError::SurfaceLayersWithUnlit)
    );
    // 旧None并未引入新serde键或资源声明；精确旧wire由Root选择性V16合同覆盖。
    let old = RenderMaterialSurface::default();
    let json = serde_json::to_value(&old).unwrap();
    assert!(json.get("anisotropy").is_none() && json.get("sheen").is_none());
    assert_eq!(
        serde_json::from_value::<RenderMaterialSurface>(json).unwrap(),
        old
    );
}
