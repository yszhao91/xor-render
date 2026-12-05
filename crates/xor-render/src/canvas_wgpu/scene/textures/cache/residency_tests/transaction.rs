//! 独立作者尺度、缺层与同账本事务合同；实际Texture/采样由整批GPU专项验证。
use super::super::test_fixtures::{assets, cached, full_revision, image_extent, limits};
use super::super::*;
use crate::{
    canvas_wgpu::{resource_budget::ResourceBudget, CanvasRenderError},
    production::MaterialTextureResidencyPolicy as Policy,
};
use std::collections::HashMap;

#[test]
fn tail_cow_cannot_discount_old_owner_and_failed_batch_keeps_its_fees() {
    let (budget, _bank) = ResourceBudget::with_initial(4103, 268);
    let mut old = budget.reserve(3648).unwrap();
    let owner = old.lease(3648).unwrap();
    let reader = owner.clone();
    let request = || {
        TextureUpdatePlan::new(
            &cached(),
            &assets(),
            &limits(),
            16 << 20,
            TexturePlanBase {
                mode: TexturePlanMode::Normal,
                fallback_needed: false,
            },
            &budget,
            Policy::MaxDimension(10),
        )
    };
    assert!(matches!(
        request(),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 188,
            reserved_bytes: 3916,
            max_bytes: 4103,
            ..
        })
    ));
    drop(owner);
    assert!(request().is_err(), "旧read仍持最后同分配票据时不能提前抵扣");
    let mut short = assets();
    short.textures.insert(0, image_extent("warm", [1, 1]));
    short.textures[1].mips.truncate(1);
    assert!(matches!(
        TextureUpdatePlan::new(
            &cached(),
            &short,
            &limits(),
            16 << 20,
            TexturePlanBase {
                mode: TexturePlanMode::Normal,
                fallback_needed: false
            },
            &budget,
            Policy::MaxDimension(10)
        ),
        Err(CanvasRenderError::InvalidTextureResidency { .. })
    ));
    assert_eq!(budget.used_bytes(), 3916);
    drop(reader);
    let plan = request().unwrap();
    assert_eq!(budget.used_bytes(), 268 + 188);
    drop(plan);
    assert_eq!(budget.used_bytes(), 268);
}

#[test]
fn identical_selected_tail_reuses_but_source_identity_and_recovery_force_new_allocation() {
    let (budget, _zero) = ResourceBudget::with_initial(10000, 0);
    let stable = TextureUpdatePlan::new(
        &cached(),
        &assets(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        Policy::MaxDimension(64),
    )
    .unwrap();
    assert!(stable.actions.is_empty());
    assert_eq!(stable.staging_bytes, 0);
    assert_eq!(stable.sampling_metadata()["paint"].scale, [1.0; 2]);
    assert_eq!(
        stable.residency_directory().len(),
        1,
        "复用也必须在未来目录内"
    );
    assert_eq!(stable.residency_directory()[0].first_source_mip, 0);
    let old_tail_shape = HashMap::from([("paint", full_revision(1, true, [9, 4], 4))]);
    let changed = TextureUpdatePlan::new(
        &old_tail_shape,
        &assets(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        Policy::MaxDimension(10),
    )
    .unwrap();
    let revision = match &changed.actions[0] {
        TextureAction::Upload { revision, .. } => *revision,
        _ => panic!("相同物理尺寸不能掩盖不同作者尺寸/first"),
    };
    let cached_tail = HashMap::from([("paint", revision)]);
    drop(changed);
    let no_change = TextureUpdatePlan::new(
        &cached_tail,
        &assets(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        Policy::MaxDimension(12),
    )
    .unwrap();
    assert!(no_change.actions.is_empty());
    assert_eq!(
        no_change.sampling_metadata()["paint"].scale,
        [37.0 / 36.0, 19.0 / 16.0]
    );
    let recovery = TextureUpdatePlan::new(
        &cached_tail,
        &assets(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::AuthoritativeRebuild,
            fallback_needed: false,
        },
        &budget,
        Policy::MaxDimension(12),
    )
    .unwrap();
    assert_eq!(recovery.reservation.remaining_bytes(), 188);
    assert_eq!(recovery.expected_mip_levels, 8);
    assert_eq!(
        recovery.residency_directory(),
        no_change.residency_directory(),
        "恢复新分配与旧实际尾可有相同描述，目录不代表allocation身份"
    );
    drop(recovery);
    assert_eq!(budget.used_bytes(), 0);
}
