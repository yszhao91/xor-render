//! 真实Device显式不授权BC；Prefer同作者尾RGBA，Require整批Err，坏Some也不能吞掉。
use super::super::{fixture as f, *};
pub(super) fn verify(scene: &CanvasSceneSnapshot, assets: &RenderAssetSnapshot) {
    let context = f::context(false);
    let config = f::config(MaterialTextureEncodingPolicy::PreferBc7);
    let mut actual = f::renderer(&context, scene, assets, config);
    let capture = f::draw(&mut actual, &context);
    let (reference, expected) = reference::image(&context, scene, assets, config);
    f::equal("e54-no-bc-prefer", &capture, &expected);
    super::super::super::texture_residency::payload::verify(
        &actual,
        &context,
        assets,
        [1; 5],
        "e54-no-bc-same-tail",
    );
    let before = actual.scene.resident_texture_budget.used_bytes();
    let old = owners::Owners::new(&actual, assets);
    let status = actual.material_texture_encoding_status();
    assert!(status
        .decisions
        .iter()
        .all(|d| d.fallback == Some(TextureEncodingFallbackReason::DeviceBcUnavailable)));
    assert!(actual.set_material_texture_encoding(MaterialTextureEncodingPolicy::RequireBc7));
    assert!(matches!(
        f::encode(&mut actual, &context, true),
        Err(crate::canvas_wgpu::CanvasRenderError::InvalidTextureEncoding { .. })
    ));
    assert_eq!(actual.scene.resident_texture_budget.used_bytes(), before);
    old.textures_same(&actual, assets);
    assert_eq!(
        actual.material_texture_encoding_status().accepted,
        MaterialTextureEncodingPolicy::PreferBc7
    );
    assert!(actual.material_texture_encoding_status().pending);
    f::json(
        "e54-no-bc-require-rejected",
        serde_json::json!({"actual_device_features":format!("{:?}",context.device().features()),
        "actual_before":before,"actual_after_reject":actual.scene.resident_texture_budget.used_bytes(),"status":f::status(&actual)}),
    );
    let accounts = lifetime::Ledgers::new(&actual);
    let refs = lifetime::Ledgers::new(&reference);
    drop((old, actual, reference));
    super::super::super::target_budget::support::wait(context.device());
    accounts.zero();
    refs.zero();
    accounts.save("e54-no-bc-final-ledgers");
}
