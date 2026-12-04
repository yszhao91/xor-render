//! 冷联合计划的真统计来源/尾一致/flags和原quota；不冒充GPU上传。
use super::test_source;
use crate::{
    canvas_wgpu::{
        CanvasRenderError,
        resource_budget::ResourceBudget,
        scene::textures::{TextureCache, TextureDeviceProfile, TexturePlanMode, TexturePolicies},
    },
    production::*,
};
fn profile() -> TextureDeviceProfile {
    TextureDeviceProfile::for_test(wgpu::Limits::default(), false)
}
fn policy(enabled: bool) -> TexturePolicies {
    TexturePolicies {
        residency: MaterialTextureResidencyPolicy::MaxDimension(2),
        encoding: MaterialTextureEncodingPolicy::Rgba8,
        normal_statistics: enabled,
    }
}
#[test]
fn statistical_pair_uses_author_tail_and_explicit_flags_in_one_original_reservation() {
    let assets = test_source::assets(1);
    let (budget, _seed) = ResourceBudget::with_initial(384, 0);
    let plan = TextureCache::plan(
        None,
        &assets,
        &profile(),
        256,
        TexturePlanMode::Normal,
        &budget,
        policy(true),
    )
    .unwrap();
    assert_eq!(
        budget.used_bytes(),
        384,
        "268B旧bank+20B作者尾+16B统计bank+80B两plane"
    );
    assert_eq!(plan.normal_statistics_directory()[0].first_source_mip, 1);
    assert_eq!(plan.normal_statistics_directory()[0].extent, [2, 2]);
    assert_eq!(plan.normal_statistics_directory()[0].mip_count, 2);
    assert_eq!(
        plan.normal_statistics_directory()[0].logical_plane_bytes(),
        Some(40)
    );
    assert_eq!(
        plan.normal_statistics_flags()["revision-image"],
        3,
        "available与positive显式映射，非raw资产bits"
    );
    assert_eq!(
        plan.staging_bytes, 6896,
        "完整保守对齐/碎片上界：作者1788B+统计5108B"
    );
    drop(plan);
    assert_eq!(budget.used_bytes(), 0);
    let (old, _seed) = ResourceBudget::with_initial(288, 0);
    let legacy = TextureCache::plan(
        None,
        &assets,
        &profile(),
        256,
        TexturePlanMode::Normal,
        &old,
        policy(false),
    )
    .unwrap();
    assert_eq!(old.used_bytes(), 288);
    assert!(!legacy.normal_statistics_enabled());
    assert!(legacy.normal_statistics_directory().is_empty());
    assert!(legacy.normal_statistics_flags().is_empty());
    drop(legacy);
    assert_eq!(old.used_bytes(), 0);
}
#[test]
fn bad_or_mismatched_statistical_some_and_original_low_quota_fail_before_reserve() {
    let assets = test_source::assets(1);
    let (budget, _seed) = ResourceBudget::with_initial(383, 0);
    assert!(matches!(
        TextureCache::plan(
            None,
            &assets,
            &profile(),
            256,
            TexturePlanMode::Normal,
            &budget,
            policy(true)
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 384,
            max_bytes: 383,
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), 0);
    let mut bad = assets.clone();
    bad.normal_statistics[0].texture_revision += 1;
    for enabled in [false, true] {
        assert!(matches!(
            TextureCache::plan(
                None,
                &bad,
                &profile(),
                256,
                TexturePlanMode::Normal,
                &budget,
                policy(enabled)
            ),
            Err(CanvasRenderError::InvalidTextureEncoding { .. })
        ));
    }
    let mut bad = assets.clone();
    let chain = std::sync::Arc::make_mut(&mut bad.normal_statistics[0].chain);
    std::sync::Arc::make_mut(&mut chain.mips[0].mean_qxx)[0] ^= 1;
    assert!(
        matches!(
            TextureCache::plan(
                None,
                &bad,
                &profile(),
                256,
                TexturePlanMode::Normal,
                &budget,
                policy(false)
            ),
            Err(CanvasRenderError::InvalidTextureEncoding { .. })
        ),
        "坏Some不能在旧模式伪装Absent"
    );
    assert_eq!(budget.used_bytes(), 0);
}
