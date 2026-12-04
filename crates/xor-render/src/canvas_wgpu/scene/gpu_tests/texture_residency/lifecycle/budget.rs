//! 真实低quota与缺作者尾失败原子性；所有旧owner/图/命令退出后原ledger最终0。
use super::super::{fixture as f, *};
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn verify(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let policy = MaterialTextureResidencyPolicy::MaxDimension(32);
    let firsts = f::firsts(assets, 32);
    let bytes = assets
        .textures
        .iter()
        .zip(firsts)
        .map(|(asset, first)| {
            asset.mips[first as usize..]
                .iter()
                .map(|mip| mip.rgba8.len() as u64)
                .sum::<u64>()
        })
        .sum::<u64>()
        + 268;
    let config = ProductionRendererConfig {
        resident_texture_budget_bytes: bytes,
        ..f::config(policy)
    };
    let mut actual = f::renderer(context, scene, assets, config);
    let baseline = f::draw(&mut actual, context);
    let owners = super::super::owners::Owners::new(&actual, assets);
    let ledger = actual.scene.resident_texture_budget.clone();
    let table_ledger = actual.scene.instance_buffers.resource_budget().clone();
    let before = ledger.used_bytes();
    assert_eq!(before, bytes, "quota只来自实际tail总容量与四fallback");
    assert!(matches!(
        actual.set_material_texture_residency(MaterialTextureResidencyPolicy::MaxDimension(0)),
        Err(CanvasRenderError::InvalidTextureResidency { .. })
    ));
    assert_eq!(actual.material_texture_residency_status().requested, policy);
    actual
        .set_material_texture_residency(MaterialTextureResidencyPolicy::Full)
        .unwrap();
    assert!(matches!(
        f::encode(&mut actual, context, true),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { .. })
    ));
    assert_eq!(ledger.used_bytes(), before);
    owners.assert_texture_same(&actual, assets);
    assert_eq!(actual.material_texture_residency_status().accepted, policy);
    assert!(actual.material_texture_residency_status().pending);
    actual.set_material_texture_residency(policy).unwrap();
    f::equal(
        "e52-budget-rejected-retry",
        &f::draw(&mut actual, context),
        &baseline,
    );
    let after_reject = ledger.used_bytes();
    // 合法短链缺少所需作者mip：不能回Full/checker并伪装策略accepted。
    let mut short = assets.clone();
    short.textures[0].mips.truncate(1);
    short.textures[0].revision += 1;
    actual.set_assets(&short);
    assert!(matches!(
        f::encode(&mut actual, context, true),
        Err(CanvasRenderError::InvalidTextureResidency { .. })
    ));
    assert_eq!(ledger.used_bytes(), before);
    owners.assert_texture_same(&actual, assets);
    actual.set_assets(assets);
    let retried = f::draw(&mut actual, context);
    f::equal("e52-budget-shortchain-retry", &retried, &baseline);
    let before_drop = ledger.used_bytes();
    let table_before_drop = table_ledger.used_bytes();
    let capacity = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .resident_stats()
        .current_capacity_bytes;
    let sampling_capacity = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .sampling_capacity_bytes();
    f::save("e52-budget-accepted", &actual, &retried);
    drop((owners, actual));
    super::super::super::target_budget::support::wait(context.device());
    f::json(
        "e52-budget-ledgers",
        serde_json::json!({"actual_limit":ledger.limit_bytes(),"actual_before":before,
        "actual_after_reject":after_reject,"actual_before_drop":before_drop,"actual_final":ledger.used_bytes(),
        "actual_current_texture_capacity":capacity,"actual_current_sampling_capacity":sampling_capacity,
        "actual_table_before_drop":table_before_drop,"actual_table_final":table_ledger.used_bytes()}),
    );
    assert_eq!(ledger.used_bytes(), 0);
    assert_eq!(table_ledger.used_bytes(), 0);
}
