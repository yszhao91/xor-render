//! 场景实际使用的Coverage来源只能走覆盖槽；不扩大旧None用途。
use crate::{canvas_scene::*, production::*};
use std::sync::Arc;
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe};

#[test]
fn coverage_provenance_scene_accepts_base_color_and_rejects_unrelated_roles() {
    let provenance = TextureMipProvenance::for_recipe(TextureMipRecipe::Color {
        alpha: TextureAlphaFilter::cutoff_coverage(0.5, 1.).unwrap(),
    })
    .unwrap();
    let mut assets = RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            key: "mask".into(),
            revision: 1,
            srgb: true,
            mip_provenance: Some(provenance),
            cooked_bc7: None,
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([128, 100, 80, 255]),
            }],
        }],
        ..Default::default()
    };
    let mut object = CanvasSceneObject::new("source", CanvasSceneShape::Cube);
    object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    object.material.inline_surface.alpha_cutoff = 0.5;
    object.material.inline_textures.base_color = Some("mask".into());
    let mut scene = CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    validate_render_scene_assets(&scene, &assets).unwrap();
    scene.objects[0].material.inline_textures.emissive = Some("mask".into());
    let error = validate_render_scene_assets(&scene, &assets).unwrap_err();
    assert_eq!(error.domain, "纹理mip用途");
    assert!(error.reason.contains("emissive"));
    scene.objects[0].material.inline_textures.emissive = None;
    scene.objects[0].material.inline_textures.normal = Some("mask".into());
    assert_eq!(
        validate_render_scene_assets(&scene, &assets)
            .unwrap_err()
            .domain,
        "纹理mip用途"
    );
    // 历史None不被反推为Coverage；原显式语义门不会扩大未用源闭包。
    assets.textures[0].mip_provenance = None;
    validate_render_scene_assets(&scene, &assets).unwrap();
}
