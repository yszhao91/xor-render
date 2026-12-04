//! 无Device的准入/修订合同；真实Texture/BG/readback与取消由独立GPU专项负责。
use super::{
    test_fixtures::{assets, cached, limits},
    *,
};
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::MaterialTextureResidencyPolicy,
};
use xor_asset::{TextureAlphaFilter, TextureMipProvenance, TextureMipRecipe};

fn color() -> TextureMipProvenance {
    TextureMipProvenance::v1(TextureMipRecipe::Color {
        alpha: TextureAlphaFilter::Independent,
    })
    .unwrap()
}

fn plan(
    revisions: &HashMap<&str, Revision>,
    assets: &crate::production::RenderAssetSnapshot,
    budget: &ResourceBudget,
) -> Result<TextureUpdatePlan, CanvasRenderError> {
    TextureUpdatePlan::new(
        revisions,
        assets,
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        budget,
        MaterialTextureResidencyPolicy::Full,
    )
}

#[test]
fn e55_provenance_only_change_requires_cow_keeps_old_owner_and_final_future_map() {
    let mut next = assets();
    next.textures[0].mip_provenance = Some(color());
    let old_revisions = cached();
    let (low_budget, low_owner) = ResourceBudget::with_initial(7563, 3916);
    assert!(matches!(
        plan(&old_revisions, &next, &low_budget),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 3648,
            reserved_bytes: 3916,
            max_bytes: 7563,
            ..
        })
    ));
    assert_eq!(low_budget.used_bytes(), 3916);
    drop(low_owner);
    assert_eq!(low_budget.used_bytes(), 0);
    let (budget, owner) = ResourceBudget::with_initial(7564, 3916);
    let reader = owner.clone();
    let changed = plan(&old_revisions, &next, &budget).unwrap();
    assert_eq!(changed.reservation.remaining_bytes(), 3648);
    assert!(changed.staging_bytes > 3648);
    assert_eq!(changed.mip_provenances().get("paint"), Some(&color()));
    let TextureAction::Upload { revision, .. } = &changed.actions[0] else {
        panic!("来源改变必须新分配");
    };
    assert_eq!(revision.mip_provenance, Some(color()));
    drop(changed);
    assert_eq!(budget.used_bytes(), 3916);
    drop(owner);
    assert_eq!(budget.used_bytes(), 3916);
    // 最终来源None必须清除未来标签，不从旧cache或先前同key的来源补回Some。
    let mut legacy_final = next.textures[0].clone();
    legacy_final.mip_provenance = None;
    next.textures.push(legacy_final);
    let stable = plan(&old_revisions, &next, &budget).unwrap();
    assert!(stable.actions.is_empty());
    assert!(stable.mip_provenances().is_empty());
    assert_eq!(stable.staging_bytes, 0);
    drop(stable);
    drop(reader);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn e55_explicit_broken_sources_reject_before_reservation_without_checker_success() {
    let (budget, _zero) = ResourceBudget::with_initial(3916, 0);
    let mut broken = assets();
    broken.textures[0].mip_provenance = Some(color());
    broken.textures[0].mips[0].rgba8 = Arc::from([0]);
    // 即使同key有最终合法None，损坏Some也不能被最终值规则吞掉。
    broken.textures.push(assets().textures.remove(0));
    assert!(matches!(
        plan(&HashMap::new(), &broken, &budget),
        Err(CanvasRenderError::InvalidTextureMipProvenance { .. })
    ));
    assert_eq!(budget.used_bytes(), 0);
    broken.textures.remove(0);
    let valid = plan(&HashMap::new(), &broken, &budget).unwrap();
    assert_eq!(valid.reservation.remaining_bytes(), 3648);
    drop(valid);
    let mut explicit = assets();
    explicit.textures[0].mip_provenance = Some(color());
    assert!(matches!(
        TextureUpdatePlan::new(
            &HashMap::new(),
            &explicit,
            &limits(),
            4,
            TexturePlanBase {
                mode: TexturePlanMode::Normal,
                fallback_needed: false
            },
            &budget,
            MaterialTextureResidencyPolicy::Full
        ),
        Err(CanvasRenderError::InvalidTextureMipProvenance { .. })
    ));
    assert_eq!(budget.used_bytes(), 0);
    explicit.textures[0].mip_provenance = None;
    let legacy = TextureUpdatePlan::new(
        &HashMap::new(),
        &explicit,
        &limits(),
        4,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        MaterialTextureResidencyPolicy::Full,
    )
    .unwrap();
    assert_eq!(legacy.rejected, 1);
    assert!(matches!(
        legacy.actions.as_slice(),
        [TextureAction::Remove(_)]
    ));
    assert_eq!(budget.used_bytes(), 0);
}
