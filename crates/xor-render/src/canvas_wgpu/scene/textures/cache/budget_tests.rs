//! 不创GPU资源的准入合同；真实采样/取消与版本寿命另由设备专项验证。
use super::test_fixtures::{assets, cached, image, limits};
use super::*;
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::{MaterialTextureResidencyPolicy, RenderAssetSnapshot},
};

#[test]
fn initial_whole_mip_and_bank_sum_admit_exact_limit_refund_on_drop() {
    let (budget, _zero) = ResourceBudget::with_initial(3916, 0);
    let plan = super::super::TextureCache::plan(
        None,
        &assets(),
        &super::super::TextureDeviceProfile::for_test(limits(), false),
        16 << 20,
        TexturePlanMode::Normal,
        &budget,
        crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(
            MaterialTextureResidencyPolicy::Full,
        ),
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 3916);
    assert_eq!(plan.reservation.remaining_bytes(), 3916);
    assert_eq!(plan.expected_resource_count, 5);
    assert_eq!(plan.expected_mip_levels, 10);
    assert!(plan.staging_bytes > 3648, "行padding不属于常驻容量");
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn one_byte_short_rejects_without_partial_charge_including_empty_bank() {
    for (quota, snapshot, request) in [
        (3915, assets(), 3916),
        (267, RenderAssetSnapshot::default(), 268),
    ] {
        let (budget, _zero) = ResourceBudget::with_initial(quota, 0);
        assert!(
            matches!(super::super::TextureCache::plan(None, &snapshot, &super::super::TextureDeviceProfile::for_test(limits(), false), 16 << 20, TexturePlanMode::Normal, &budget, crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(MaterialTextureResidencyPolicy::Full)),
            Err(CanvasRenderError::GpuResourceBudgetExceeded { resource: "常驻材质纹理", requested_bytes, reserved_bytes: 0, max_bytes })
            if requested_bytes == request && max_bytes == quota)
        );
        assert_eq!(budget.used_bytes(), 0);
    }
}

#[test]
fn fallback_split_once_and_aliases_hold_only_their_268_bytes() {
    let (budget, _zero) = ResourceBudget::with_initial(3916, 0);
    let mut plan = super::super::TextureCache::plan(
        None,
        &assets(),
        &super::super::TextureDeviceProfile::for_test(limits(), false),
        16 << 20,
        TexturePlanMode::Normal,
        &budget,
        crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(
            MaterialTextureResidencyPolicy::Full,
        ),
    )
    .unwrap();
    let bank = plan.take_fallback_leases().unwrap();
    assert_eq!(bank.each_ref().map(|lease| lease.bytes()), [4, 4, 4, 256]);
    for i in 0..4 {
        for j in 0..i {
            assert!(!bank[i].same_allocation(&bank[j]));
        }
    }
    assert!(plan.take_fallback_leases().is_none());
    assert_eq!(plan.reservation.remaining_bytes(), 3648);
    let aliases = bank.clone();
    drop(plan);
    assert_eq!(budget.used_bytes(), 268);
    drop(bank);
    assert_eq!(budget.used_bytes(), 268);
    drop(aliases);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn stable_revision_is_free_but_authoritative_rebuild_reserves_all_asset_mips() {
    let (budget, _bank) = ResourceBudget::with_initial(7564, 268);
    let mut old = budget.reserve(3648).unwrap();
    let _old_texture = old.lease(3648).unwrap();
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
        MaterialTextureResidencyPolicy::Full,
    )
    .unwrap();
    assert!(stable.actions.is_empty());
    assert_eq!(stable.staging_bytes, 0);
    assert_eq!(budget.used_bytes(), 3916);
    let mut rebuild = TextureUpdatePlan::new(
        &cached(),
        &assets(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::AuthoritativeRebuild,
            fallback_needed: false,
        },
        &budget,
        MaterialTextureResidencyPolicy::Full,
    )
    .unwrap();
    assert_eq!(rebuild.actions.len(), 1);
    assert_eq!(rebuild.reservation.remaining_bytes(), 3648);
    assert!(rebuild.take_fallback_leases().is_none());
    assert_eq!(budget.used_bytes(), 7564);
    drop(rebuild);
    assert_eq!(budget.used_bytes(), 3916);
}

#[test]
fn old_reader_and_current_owner_block_new_version_until_last_drop() {
    let (budget, _bank) = ResourceBudget::with_initial(7563, 268);
    let mut old = budget.reserve(3648).unwrap();
    let owner = old.lease(3648).unwrap();
    let reader = owner.clone();
    for _ in 0..2 {
        assert!(matches!(
            TextureUpdatePlan::new(
                &cached(),
                &assets(),
                &limits(),
                16 << 20,
                TexturePlanBase {
                    mode: TexturePlanMode::AuthoritativeRebuild,
                    fallback_needed: false
                },
                &budget,
                MaterialTextureResidencyPolicy::Full,
            ),
            Err(CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 3648,
                reserved_bytes: 3916,
                max_bytes: 7563,
                ..
            })
        ));
        assert_eq!(budget.used_bytes(), 3916);
    }
    drop(owner);
    assert_eq!(budget.used_bytes(), 3916);
    drop(reader);
    assert_eq!(budget.used_bytes(), 268);
    let plan = TextureUpdatePlan::new(
        &cached(),
        &assets(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::AuthoritativeRebuild,
            fallback_needed: false,
        },
        &budget,
        MaterialTextureResidencyPolicy::Full,
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 3916);
    drop(plan);
    assert_eq!(budget.used_bytes(), 268);
}

#[test]
fn same_pixels_different_keys_admit_one_physical_allocation_at_exact_limit() {
    let first = image("paint");
    let mut second = first.clone();
    second.key = "other".into();
    assert!(std::sync::Arc::ptr_eq(
        &first.mips[0].rgba8,
        &second.mips[0].rgba8
    ));
    let snapshot = RenderAssetSnapshot {
        textures: vec![first, second],
        ..Default::default()
    };
    let (budget, _zero) = ResourceBudget::with_initial(3916, 0);
    let plan = super::super::TextureCache::plan(
        None,
        &snapshot,
        &super::super::TextureDeviceProfile::for_test(limits(), false),
        16 << 20,
        TexturePlanMode::Normal,
        &budget,
        crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(
            MaterialTextureResidencyPolicy::Full,
        ),
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 3916);
    assert_eq!(plan.actions.len(), 2);
    assert!(matches!(plan.actions[1], TextureAction::Alias { .. }));
    assert_eq!(plan.expected_resource_count, 5);
    assert_eq!(plan.expected_mip_levels, 10);
    assert_eq!(&*plan.physical_graph.logical_root_slots, &[0, 0]);
    assert_eq!(&*plan.physical_graph.new_upload_root_slots, &[0]);
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn deletion_plan_cannot_erase_old_owner_fees_and_format_change_allocates() {
    let (budget, _bank) = ResourceBudget::with_initial(7564, 268);
    let mut old = budget.reserve(3648).unwrap();
    let _old_texture = old.lease(3648).unwrap();
    let empty = TextureUpdatePlan::new(
        &cached(),
        &RenderAssetSnapshot::default(),
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        MaterialTextureResidencyPolicy::Full,
    )
    .unwrap();
    assert!(empty.live.is_empty());
    assert_eq!(budget.used_bytes(), 3916);
    let mut changed = assets();
    changed.textures[0].srgb = false;
    let plan = TextureUpdatePlan::new(
        &cached(),
        &changed,
        &limits(),
        16 << 20,
        TexturePlanBase {
            mode: TexturePlanMode::Normal,
            fallback_needed: false,
        },
        &budget,
        MaterialTextureResidencyPolicy::Full,
    )
    .unwrap();
    assert_eq!(budget.used_bytes(), 7564);
    match &plan.actions[0] {
        TextureAction::Upload { layout, .. } => {
            assert_eq!(layout.format, wgpu::TextureFormat::Rgba8Unorm)
        }
        TextureAction::Remove(_) | TextureAction::Promote { .. } | TextureAction::Alias { .. } => {
            panic!("Full格式变化必须计划新分配")
        }
    }
}

#[test]
fn first_missing_checker_extent_is_prechecked_before_baseline_charge() {
    let device = wgpu::Limits {
        max_texture_dimension_2d: 4,
        ..limits()
    };
    let (budget, _zero) = ResourceBudget::with_initial(268, 0);
    assert!(matches!(
        super::super::TextureCache::plan(
            None,
            &RenderAssetSnapshot::default(),
            &super::super::TextureDeviceProfile::for_test(device.clone(), false),
            16 << 20,
            TexturePlanMode::Normal,
            &budget,
            crate::canvas_wgpu::scene::textures::TexturePolicies::rgba8(
                MaterialTextureResidencyPolicy::Full
            ),
        ),
        Err(CanvasRenderError::InvalidSceneMaterial { .. })
    ));
    assert_eq!(budget.used_bytes(), 0);
}
