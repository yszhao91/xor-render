//! 原生CLI检查作者、编译与绑定；实际PSO/图像由原GPU入口另验，不把此处称为GPU通过。
use super::*;

#[test]
fn invalid_model_or_mode_keeps_previous_lab_author_and_assets() {
    let mut inputs = StudioInputs::default();
    inputs.apply_xsl(DEFAULT_XSL).unwrap();
    let mut scene = super::super::super::scene::scene();
    inputs.bind(&mut scene).unwrap();
    let assets = inputs.assets.clone();
    let diagnostics = inputs.model_diagnostics();
    assert!(inputs.load_model(b"not an Owner model payload").is_err());
    assert!(inputs.select_scene("model").is_err());
    assert!(inputs.select_scene("unknown").is_err());
    assert_eq!(inputs.model_diagnostics(), diagnostics);
    assert_eq!(inputs.assets, assets);
    assert_eq!(
        inputs.apply_xsl(DEFAULT_XSL).unwrap()["reused_source"],
        true
    );
}

#[test]
fn source_errors_keep_previous_program_and_stable_inputs_keep_asset_revisions() {
    let mut inputs = StudioInputs::default();
    let first = inputs.apply_xsl(DEFAULT_XSL).unwrap();
    let mut scene = super::super::super::scene::scene();
    inputs.bind(&mut scene).unwrap();
    let old = inputs.assets.clone();
    assert!(inputs.apply_xsl("def material(:").is_err());
    assert_eq!(inputs.assets, old);
    let reused = inputs.apply_xsl(DEFAULT_XSL).unwrap();
    assert_eq!(first["digest"], reused["digest"]);
    assert_eq!(reused["reused_source"], true);
    let mut scene = super::super::super::scene::scene();
    inputs.bind(&mut scene).unwrap();
    assert_eq!(inputs.assets, old);
    assert!(scene.objects[0].material.slots[0].starts_with("studio-material-"));
    assert!(scene.objects[2].material.slots.is_empty());
    scene.objects[0].material.inline_surface.roughness = 0.8;
    inputs.bind(&mut scene).unwrap();
    assert!(inputs.assets.materials[0].revision > old.materials[0].revision);
    assert_eq!(inputs.assets.materials[1], old.materials[1]);
    assert!(Arc::ptr_eq(
        inputs.assets.materials[0].program.as_ref().unwrap(),
        old.materials[0].program.as_ref().unwrap()
    ));
}

#[test]
fn real_hdr_import_uses_owner_and_invalid_source_keeps_last_environment() {
    let mut inputs = StudioInputs::default();
    inputs
        .load_environment(include_bytes!("assets/studio_small_09_1k.hdr"))
        .unwrap();
    let old = inputs.assets.clone();
    assert_eq!(old.environments[0].width(), 1024);
    assert_eq!(old.environments[0].height(), 512);
    assert_eq!(inputs.environment.mode, EnvironmentMode::HdrIbl);
    assert!(
        old.environments[0]
            .rgba32f()
            .iter()
            .any(|pixel| pixel[0] > 1.0)
    );
    assert!(inputs.load_environment(b"invalid HDR").is_err());
    assert_eq!(inputs.assets, old);
}
