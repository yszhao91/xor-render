//! 多采样附件的独立算术与全活预算合同；CPU通过不替代真实GPU验收。
use super::FrameTargetLayout;
use crate::{
    canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget},
    production::{ProductionRendererConfig, SceneMsaaMode},
};

fn layout(extent: [u32; 2], bloom: bool, aa: bool, mode: SceneMsaaMode) -> FrameTargetLayout {
    FrameTargetLayout::new_with_sampling(&wgpu::Limits::default(), extent, bloom, aa, mode).unwrap()
}

#[test]
fn msaa_replaces_depth_and_adds_one_color_without_multisampling_post_or_shadow() {
    for extent in [[1, 1], [37, 19], [1920, 1080], [3840, 2160]] {
        let pixels = u64::from(extent[0]) * u64::from(extent[1]);
        for bloom in [false, true] {
            for aa in [false, true] {
                let base = layout(extent, bloom, aa, SceneMsaaMode::Disabled);
                let msaa = layout(extent, bloom, aa, SceneMsaaMode::Msaa4x);
                assert_eq!(msaa.scene_sample_count, 4);
                assert_eq!(msaa.hdr_bytes, 8 * pixels);
                assert_eq!(msaa.depth_bytes, 16 * pixels);
                assert_eq!(msaa.msaa_color_bytes, 32 * pixels);
                assert_eq!(msaa.logical_bytes() - base.logical_bytes(), 44 * pixels);
                assert_eq!(msaa.resource_count(), base.resource_count() + 1);
                assert_eq!(msaa.bloom_bytes, base.bloom_bytes);
                assert_eq!(msaa.spatial_aa_bytes, base.spatial_aa_bytes);
                assert_eq!(base.msaa_color_bytes, 0);
            }
        }
    }
}

#[test]
fn four_k_msaa_old_new_peak_grows_only_for_automatic_capacity() {
    let quota = ProductionRendererConfig {
        target_budget_bytes: 1 << 30,
        ..Default::default()
    }
    .sanitized()
    .target_budget_bytes;
    assert_eq!(quota, 1024 * 1024 * 1024);
    let plan = layout([3840, 2160], true, true, SceneMsaaMode::Msaa4x);
    let oracle = (8_u64 + 4 * 8 + 4 * 4 + 16 + 4) * 3840 * 2160;
    assert_eq!(plan.logical_bytes(), oracle);
    let elastic = ResourceBudget::elastic();
    let old = elastic.reserve(oracle).unwrap();
    let new = elastic.reserve(oracle).unwrap();
    assert_eq!(elastic.used_bytes(), 2 * oracle);
    drop((old, new));
    assert_eq!(elastic.used_bytes(), 0);
    let budget = ResourceBudget::with_initial(quota, 0).0;
    let reader = budget.reserve(oracle).unwrap();
    assert!(budget.reserve(oracle).is_err());
    assert_eq!(budget.used_bytes(), oracle);
    drop(reader);
    let next = budget.reserve(oracle).unwrap();
    drop(next);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn checked_msaa_capacity_rejects_overflow_before_any_gpu_creation() {
    let limits = wgpu::Limits {
        max_texture_dimension_2d: u32::MAX,
        ..Default::default()
    };
    assert_eq!(
        FrameTargetLayout::new_with_sampling(
            &limits,
            [u32::MAX, 1 << 28],
            false,
            false,
            SceneMsaaMode::Msaa4x
        )
        .unwrap_err(),
        CanvasRenderError::FrameTargetCapacityOverflow
    );
}
