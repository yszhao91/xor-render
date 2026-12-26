//! 附件描述与预算的CPU合同；GPU寿命/图像由生产专项独立验收。
use super::FrameTargetLayout;
use crate::canvas_wgpu::{
    CanvasRenderError,
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
};

fn layout(extent: [u32; 2], bloom: bool) -> FrameTargetLayout {
    FrameTargetLayout::new(&wgpu::Limits::default(), extent, bloom).unwrap()
}

#[test]
fn fixed_formats_match_the_declared_uncompressed_logical_byte_units() {
    assert_eq!(super::HDR_FORMAT.block_dimensions(), (1, 1));
    assert_eq!(super::HDR_FORMAT.block_copy_size(None), Some(8));
    assert_eq!(super::DEPTH_FORMAT.block_dimensions(), (1, 1));
    assert_eq!(
        super::DEPTH_FORMAT.block_copy_size(Some(wgpu::TextureAspect::DepthOnly)),
        Some(4)
    );
}

#[test]
fn rectangular_attachments_keep_original_extent_and_full_capacity() {
    let plan = layout([37, 19], true);
    assert_eq!([plan.width, plan.height], [37, 19]);
    assert_eq!(plan.logical_bytes(), 28 * 37 * 19);
    assert_eq!(plan.resource_count(), 4);
    assert!(!plan.bloom_fallback_shared());
}

#[test]
fn one_pixel_main_attachments_count_one_bloom_fallback() {
    let enabled = layout([1, 1], true);
    let disabled = layout([1, 1], false);
    assert_eq!(enabled.logical_bytes(), 28);
    assert_eq!(disabled.logical_bytes(), 20);
    assert_eq!(disabled.resource_count(), 3);
    assert!(disabled.bloom_fallback_shared());
}

#[test]
fn bloom_switch_replaces_two_full_textures_with_one_eight_byte_allocation() {
    let enabled = layout([640, 480], true);
    let disabled = layout([640, 480], false);
    assert_eq!(disabled.bloom_bytes, 8);
    assert_eq!(
        enabled.logical_bytes() - disabled.logical_bytes(),
        16 * 640 * 480 - 8
    );
    assert_eq!(disabled.logical_bytes(), 12 * 640 * 480 + 8);
}

#[test]
fn device_dimension_checks_each_original_main_axis() {
    let limits = wgpu::Limits {
        max_texture_dimension_2d: 128,
        ..Default::default()
    };
    assert!(FrameTargetLayout::new(&limits, [128, 128], true).is_ok());
    for extent in [[129, 1], [1, 129]] {
        assert_eq!(
            FrameTargetLayout::new(&limits, extent, true).unwrap_err(),
            CanvasRenderError::InvalidFrameTargetExtent {
                width: extent[0],
                height: extent[1],
                shadow_resolution: 0,
                max_dimension: 128,
            }
        );
    }
}

#[test]
fn pure_layout_rejects_zero_output_while_scene_empty_clip_can_skip_planning() {
    let limits = wgpu::Limits::default();
    for extent in [[0, 1], [1, 0], [0, 0]] {
        assert!(matches!(
            FrameTargetLayout::new(&limits, extent, false),
            Err(CanvasRenderError::InvalidFrameTargetExtent { .. })
        ));
    }
    let unusable = wgpu::Limits {
        max_texture_dimension_2d: 0,
        ..limits
    };
    assert!(matches!(
        FrameTargetLayout::new(&unusable, [1, 1], false),
        Err(CanvasRenderError::InvalidFrameTargetExtent { .. })
    ));
}

#[test]
fn checked_main_capacity_rejects_product_and_total_overflow() {
    let limits = wgpu::Limits {
        max_texture_dimension_2d: u32::MAX,
        ..Default::default()
    };
    for (extent, bloom) in [
        ([u32::MAX, u32::MAX], true),
        ([u32::MAX, 1 << 29], true),
        ([u32::MAX, 1 << 29], false),
    ] {
        assert_eq!(
            FrameTargetLayout::new(&limits, extent, bloom).unwrap_err(),
            CanvasRenderError::FrameTargetCapacityOverflow
        );
    }
}
#[test]
fn independent_u128_formula_covers_main_rectangles_and_bloom() {
    for [width, height] in [[1, 1], [37, 19], [640, 480], [3840, 2160]] {
        for bloom in [false, true] {
            let oracle = u128::from(width) * u128::from(height) * if bloom { 28 } else { 12 }
                + if bloom { 0 } else { 8 };
            assert_eq!(
                u128::from(layout([width, height], bloom).logical_bytes()),
                oracle
            );
        }
    }
}

#[test]
fn main_only_explicit_one_gib_keeps_four_versions_while_auto_accepts_fifth() {
    let mib = 1_048_576;
    let config = crate::production::ProductionRendererConfig {
        target_budget_bytes: 1024 * mib,
        ..Default::default()
    }
    .sanitized();
    let quota = config.target_budget_bytes;
    assert_eq!(quota, 1024 * mib);
    let plan = layout([3840, 2160], true);
    let bytes = plan.logical_bytes();
    assert_eq!(bytes, 232_243_200);
    assert_eq!(2 * bytes, 464_486_400);
    assert_eq!(3 * bytes, 696_729_600);
    let elastic = ResourceBudget::elastic();
    let versions = std::array::from_fn::<_, 5, _>(|_| elastic.reserve(bytes).unwrap());
    assert_eq!(elastic.used_bytes(), 5 * bytes);
    assert_eq!(elastic.limit_bytes(), 5 * bytes);
    drop(versions);
    assert_eq!(elastic.used_bytes(), 0);
    let smaller = ResourceBudget::with_initial(384 * mib, 0).0;
    let held = smaller.reserve(bytes).unwrap();
    assert!(matches!(
        smaller.reserve(bytes),
        Err(ResourceBudgetError::Capacity { .. })
    ));
    drop(held);

    let budget = ResourceBudget::with_initial(quota, 0).0;
    let held = [
        budget.reserve(bytes).unwrap(),
        budget.reserve(bytes).unwrap(),
        budget.reserve(bytes).unwrap(),
        budget.reserve(bytes).unwrap(),
    ];
    assert_eq!(budget.used_bytes(), 4 * bytes);
    assert_eq!(
        budget.reserve(bytes).unwrap_err(),
        ResourceBudgetError::Capacity {
            required_bytes: 5 * bytes,
            limit_bytes: quota,
        }
    );
    assert_eq!(budget.used_bytes(), 4 * bytes);
    drop(held);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn unused_target_plan_refunds_whole_new_bundle_while_reader_keeps_old_charge() {
    let old = layout([64, 64], false);
    let next = layout([80, 80], false);
    let quota = old.logical_bytes() + next.logical_bytes();
    let budget = ResourceBudget::with_initial(quota, 0).0;
    let current = leases_for_layout(&budget, old);
    let reader = current.clone();
    drop(current);
    assert_eq!(budget.used_bytes(), old.logical_bytes());
    let admitted = budget.reserve(next.logical_bytes()).unwrap();
    assert_eq!(budget.used_bytes(), quota);
    let before = budget.used_bytes();
    assert!(budget.reserve(1).is_err());
    assert_eq!(budget.used_bytes(), before);
    drop(admitted);
    assert_eq!(budget.used_bytes(), old.logical_bytes());
    let retry = budget.reserve(next.logical_bytes()).unwrap();
    drop(reader);
    assert_eq!(budget.used_bytes(), next.logical_bytes());
    drop(retry);
    assert_eq!(budget.used_bytes(), 0);
}

/// 只检验纯描述向元数据凭证的移交，不把CPU别名模拟当作实际GPU命令寿命证明。
fn leases_for_layout(budget: &ResourceBudget, layout: FrameTargetLayout) -> Vec<ResourceLease> {
    let mut reservation = budget.reserve(layout.logical_bytes()).unwrap();
    let mut bytes = vec![layout.hdr_bytes, layout.depth_bytes, layout.bloom_bytes];
    if !layout.bloom_fallback_shared() {
        bytes.push(layout.bloom_bytes);
    }
    let leases = bytes
        .into_iter()
        .map(|bytes| reservation.lease(bytes).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(reservation.remaining_bytes(), 0);
    assert_eq!(leases.len(), layout.resource_count() as usize);
    leases
}
