//! 不插入任何submit/readback的唯一Pending取消；下一帧消费同政策权威恢复。
use super::*;
pub(super) fn verify(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    mut config: ProductionRendererConfig,
    actual: &mut WgpuCanvasRenderer,
) -> f::Capture {
    let old = owners::Owners::new(actual, assets);
    actual.set_material_texture_encoding(MaterialTextureEncodingPolicy::PreferBc7);
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(2))
        .unwrap();
    let canceled = f::encode(actual, context, true).unwrap();
    // 此处严格没有其他Pending，也不插GPU probe或queue.submit。
    drop(canceled);
    assert!(
        actual.material_texture_encoding_status().pending,
        "唯一资产Copy全取消须触发权威恢复"
    );
    let restored = f::draw(actual, context);
    assert!(!actual.material_texture_encoding_status().pending);
    assert_eq!(
        actual.material_texture_encoding_status().accepted,
        MaterialTextureEncodingPolicy::PreferBc7
    );
    let status = actual.material_texture_encoding_status();
    assert!(status
        .decisions
        .iter()
        .all(|d| d.fallback == Some(TextureEncodingFallbackReason::UnalignedTailBase)));
    old.rebuilt(actual, assets);
    config.material_texture_residency = MaterialTextureResidencyPolicy::MaxDimension(2);
    let (reference, expected) = reference::image(context, scene, assets, config);
    f::equal("e54-cancel-recovery", &restored, &expected);
    super::super::super::super::texture_residency::payload::verify(
        actual,
        context,
        assets,
        [2; 5],
        "e54-recovered-rgba-tail",
    );
    f::json(
        "e54-cancel-recovery-state",
        serde_json::json!({"actual_status":f::status(actual),
        "actual_diagnostics":actual.diagnostics(),"actual_texture_used":actual.scene.resident_texture_budget.used_bytes()}),
    );
    drop((old, reference));
    restored
}
