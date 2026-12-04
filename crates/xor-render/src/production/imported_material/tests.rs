use super::*;

#[test]
fn material_source_and_instances_preserve_alpha_and_validate_cutoff() {
    let source = "schema='xor-material/12'\nname='leaf'\n[parameters]\nalpha_mode='MASK'\nalpha_cutoff=1.25\n";
    let payload = MaterialPayload::from_toml_str(source).unwrap();
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("leaf", 1, &payload, str::to_string).unwrap()
    else {
        panic!()
    };
    assert_eq!(base.surface.alpha_mode, super::super::RenderAlphaMode::Mask);
    assert_eq!(base.surface.alpha_cutoff, 1.25);
    let mut child = payload.clone();
    child.parent = Some("leaf".into());
    child.name = "child".into();
    child.parameters.alpha_cutoff = Some(0.375);
    let ImportedRenderMaterial::Instance(child) =
        material_from_payload("child", 2, &child, str::to_string).unwrap()
    else {
        panic!()
    };
    let library =
        super::super::CompiledMaterialLibrary::compile(&super::super::RenderAssetSnapshot {
            materials: vec![base],
            material_instances: vec![child],
            ..Default::default()
        });
    assert_eq!(library.get("child").unwrap().surface.alpha_cutoff, 0.375);
    for cutoff in [f32::NAN, f32::INFINITY, -1.0] {
        let mut invalid = payload.clone();
        invalid.parameters.alpha_cutoff = Some(cutoff);
        assert!(invalid.validate().is_err());
    }
    let legacy: super::super::RenderMaterialSurface = serde_json::from_str(r#"{"base_color":[1,1,1,1],"metallic":0,"roughness":0.55,"emissive_color":[1,1,1],"emissive_strength":0,"normal_scale":1,"occlusion_strength":1,"unlit":false}"#).unwrap();
    assert_eq!(legacy.alpha_mode, super::super::RenderAlphaMode::Opaque);
    assert_eq!(legacy.alpha_cutoff, 0.5);
}

#[test]
fn base_and_instance_payloads_share_one_conversion_contract() {
    let mut base = MaterialPayload {
        name: "Paint".into(),
        ..Default::default()
    };
    base.parameters.roughness = Some(0.32);
    base.textures.normal = Some("textures/paint_normal.png".into());
    let ImportedRenderMaterial::Material(base) =
        material_from_payload("paint", 7, &base, |path| format!("asset:{path}")).unwrap()
    else {
        panic!("基础材质应转换为 RenderMaterialAsset");
    };
    assert_eq!(base.surface.roughness, 0.32);
    assert_eq!(
        base.textures.normal.as_deref(),
        Some("asset:textures/paint_normal.png")
    );

    let instance = MaterialPayload {
        name: "Red Paint".into(),
        parent: Some("materials/paint.mat".into()),
        ..Default::default()
    };
    let ImportedRenderMaterial::Instance(instance) =
        material_from_payload("red", 8, &instance, str::to_string).unwrap()
    else {
        panic!("带 parent 的材质应转换为实例");
    };
    assert_eq!(instance.parent, "materials/paint.mat");
}
