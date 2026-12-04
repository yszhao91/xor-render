//! 编码COW保持geometry/objects/LOD；旧BG和旧完整Pending都沿原费用真实消费。
use super::super::{fixture as f, *};
mod cancellation;
pub(super) fn verify(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    config: ProductionRendererConfig,
    actual: &mut WgpuCanvasRenderer,
    baseline: &f::Capture,
    old: owners::Owners,
) -> f::Capture {
    let ledger = actual.scene.resident_texture_budget.clone();
    let before = ledger.used_bytes();
    let old_history = super::super::super::data_layers::fixture::words(
        context,
        actual.scene.lod.as_ref().unwrap().test_history(),
        "e54-history-before-norender",
    );
    let old_words = super::super::super::texture_residency::sampling_probe::words_with_group(
        actual,
        context,
        "e54-old-bg48-before",
        Some(&old.groups[0].0),
    );
    let held = f::encode(actual, context, true).unwrap();
    assert!(actual.set_material_texture_encoding(MaterialTextureEncodingPolicy::Rgba8));
    assert!(actual.material_texture_encoding_status().pending);
    let copy_only = f::encode(actual, context, false).unwrap();
    assert_eq!(
        actual.material_texture_encoding_status().accepted,
        MaterialTextureEncodingPolicy::Rgba8
    );
    assert!(
        !actual.material_texture_encoding_status().pending,
        "编码accepted是Copy-only准入，不是Raster/呈现"
    );
    copy_only.submit(context);
    let copied_used = ledger.used_bytes();
    assert_eq!(
        copied_used,
        before + 5 * 84,
        "旧BC7 owner和新RGBA尾按实际字节同时收费"
    );
    assert_eq!(
        super::super::super::data_layers::fixture::words(
            context,
            actual.scene.lod.as_ref().unwrap().test_history(),
            "e54-history-after-norender"
        ),
        old_history
    );
    old.geometry_same(actual, assets);
    old.textures_changed(actual, assets);
    lifetime::texture_only(actual);
    let rgba = f::draw(actual, context);
    let (reference, expected) = reference::image(context, scene, assets, config);
    f::equal("e54-rgba-policy", &rgba, &expected);
    assert_eq!(
        super::super::super::texture_residency::sampling_probe::words_with_group(
            actual,
            context,
            "e54-old-bg48-after",
            Some(&old.groups[0].0)
        ),
        old_words
    );
    for ((texture, lease), asset) in old.textures.iter().zip(&assets.textures) {
        assert_eq!(lease.bytes(), 48);
        for (level, mip) in asset.cooked_bc7.as_ref().unwrap().mips[1..]
            .iter()
            .enumerate()
        {
            let raw = payload::read(texture, level as u32, [mip.width, mip.height], context);
            super::super::super::image::save(
                &format!("e54-old-bc7-{}-mip{level}", asset.key),
                "bc7",
                &raw,
            );
            assert_eq!(
                raw.as_slice(),
                mip.blocks.as_ref(),
                "COW不能重写旧actual BC7"
            );
        }
    }
    f::equal("e54-old-bc7-command", &held.submit(context), baseline);
    assert!(actual.set_material_texture_encoding(MaterialTextureEncodingPolicy::RequireBc7));
    let restored = f::draw(actual, context);
    old.geometry_same(actual, assets);
    old.textures_changed(actual, assets);
    lifetime::texture_only(actual);
    f::equal("e54-bc7-reaccepted", &restored, baseline);
    payload::verify(actual, context, assets, 1, "e54-reaccepted-blocks");
    f::json(
        "e54-cow-ledger",
        serde_json::json!({"actual_before":before,"actual_after_rgba_copy":copied_used,
        "actual_after_bc7":ledger.used_bytes(),"actual_old_bg_original_leases":old.groups.iter().map(|(_,ls)|
            ls.iter().map(|l|(l.id(),l.bytes())).collect::<Vec<_>>()).collect::<Vec<_>>(),"status":f::status(actual)}),
    );
    drop((old, reference));
    cancellation::verify(context, scene, assets, config, actual)
}
