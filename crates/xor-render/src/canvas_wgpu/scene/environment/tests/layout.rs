use super::super::{
    budget::{admit, upload_staging},
    layout::{BANK_BYTES, EnvironmentLayout, texture_bytes},
    parameters::SlabLayout,
    recipes::{DEFAULT_MAX_EVALUATIONS, RecipePlan},
    tickets::HdrTickets,
};
use super::capabilities;
use crate::canvas_wgpu::{CanvasRenderError, resource_budget::ResourceBudget};

fn expected_bytes(mut width: u64, mut height: u64, layers: u64, mips: u32) -> u64 {
    let mut total = 0;
    for _ in 0..mips {
        total += width * height * layers * 8;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    total
}

#[test]
fn full_rectangular_mips_use_independent_rgba16f_formula() {
    for (extent, layers, mips) in [([37, 19], 1, 6), ([256, 256], 6, 9), ([1, 1], 6, 1)] {
        assert_eq!(
            texture_bytes(extent, layers, mips).unwrap(),
            expected_bytes(
                u64::from(extent[0]),
                u64::from(extent[1]),
                u64::from(layers),
                mips
            )
        );
    }
    assert_eq!(BANK_BYTES, 48 + 8 + 64);
}

#[test]
fn layout_rejects_empty_overflow_and_invalid_mip_span() {
    assert!(texture_bytes([0, 1], 1, 1).is_err());
    assert!(texture_bytes([1, 1], 0, 1).is_err());
    assert!(texture_bytes([1, 1], 1, 2).is_err());
    assert!(matches!(
        texture_bytes([u32::MAX; 2], u32::MAX, 1),
        Err(CanvasRenderError::EnvironmentCapacityOverflow)
    ));
}

#[test]
fn adaptive_source_cube_thresholds_and_actual_payload_are_validated() {
    let capabilities = capabilities();
    for (width, source) in [
        (2_u32, 256),
        (6, 256),
        (1024, 256),
        (1026, 512),
        (4096, 1024),
    ] {
        let extent = [width, width / 2];
        let layout =
            EnvironmentLayout::new(&capabilities, extent, u64::from(width).pow(2) * 4).unwrap();
        assert_eq!(layout.source_cube_size, source);
        assert_eq!(layout.source_mip_count, u32::BITS - source.leading_zeros());
        assert!(EnvironmentLayout::new(&capabilities, extent, layout.panorama_bytes - 1).is_err());
    }
    assert!(EnvironmentLayout::new(&capabilities, [4098, 2049], 0).is_err());
    assert!(EnvironmentLayout::new(&capabilities, [3, 1], 0).is_err());
    let mut restricted = capabilities;
    restricted.limits.max_texture_dimension_2d = 1024;
    assert!(EnvironmentLayout::new(&restricted, [2048, 1024], 2048 * 1024 * 8).is_err());
}

#[test]
fn default_and_maximum_cold_capacity_include_every_actual_scratch_allocation() {
    let capabilities = capabilities();
    for (width, expected, recipes, slab) in [
        (1024_u32, 12_992_544, 128, 32_768),
        (4096, 138_829_344, 158, 40_448),
    ] {
        let layout = EnvironmentLayout::new(
            &capabilities,
            [width, width / 2],
            u64::from(width).pow(2) * 4,
        )
        .unwrap();
        let plan = RecipePlan::new(&layout, &capabilities, true, DEFAULT_MAX_EVALUATIONS).unwrap();
        assert_eq!(plan.recipes.len(), recipes);
        assert_eq!(plan.slab.bytes, slab);
        // 两张RGBA32F投影表按实际32²×6×16B计费，不能套用RGBA16F公式。
        let projection_bytes = 32 * 32 * 6 * 16;
        assert_eq!(layout.projection_radiance_bytes, projection_bytes);
        assert_eq!(layout.projection_directions_bytes, projection_bytes);
        let budget = ResourceBudget::with_initial(u64::MAX, 0).0;
        let (tickets, bytes) =
            HdrTickets::plan(&budget, &layout, plan.slab.bytes, false, true).unwrap();
        assert_eq!(bytes, expected);
        assert_eq!(budget.used_bytes(), bytes);
        assert_eq!(
            layout.diffuse_bytes + layout.prefilter_bytes + layout.dfg_bytes + 64,
            4_374_576
        );
        drop(tickets);
        assert_eq!(budget.used_bytes(), 0);
    }
}

#[test]
fn whole_admission_rejects_one_byte_and_drop_rolls_back_without_gpu_handles() {
    let budget = ResourceBudget::with_initial(120, 0).0;
    let leases = admit(&budget, &[48, 8, 64]).unwrap();
    assert_eq!(budget.used_bytes(), 120);
    assert!(matches!(
        admit(&budget, &[1]),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 1,
            reserved_bytes: 120,
            max_bytes: 120,
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), 120);
    let reader = leases[0].clone();
    drop(leases);
    assert_eq!(budget.used_bytes(), 48);
    drop(reader);
    assert_eq!(budget.used_bytes(), 0);
    assert!(admit(&budget, &[u64::MAX, 1]).is_err());
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn slab_offsets_and_capacity_are_validated_before_mapping() {
    let mut limits = wgpu::Limits::default();
    let slab = SlabLayout::new(&limits, 128).unwrap();
    assert_eq!(slab.bytes, 128 * 256);
    assert_eq!(slab.offset(127), 127 * 256);
    limits.max_buffer_size = slab.bytes - 1;
    assert!(SlabLayout::new(&limits, 128).is_err());
    limits.max_buffer_size = u64::MAX;
    assert!(SlabLayout::new(&limits, usize::MAX).is_err());
    limits.min_uniform_buffer_offset_alignment = 0;
    assert!(SlabLayout::new(&limits, 1).is_err());
    limits.min_uniform_buffer_offset_alignment = 3;
    assert!(
        SlabLayout::new(&limits, 1).is_err(),
        "mapped实际长度也必须4B对齐"
    );
}

#[test]
fn upload_staging_covers_odd_width_alignment_and_all_chunk_tail_loss() {
    let limits = wgpu::Limits::default();
    // 37×19×8字节，每行512，块长4092会浪费508；部分起点和行对齐另行预留。
    assert_eq!(
        upload_staging([37, 19], 4092, &limits).unwrap(),
        512 * 19 + 511 + 255 + 508 * 2
    );
    assert!(upload_staging([37, 19], 508, &limits).is_err());
    assert!(upload_staging([37, 19], 4093, &limits).is_err());
    assert!(upload_staging([0, 19], 4096, &limits).is_err());
}

#[test]
fn both_projection_allocations_admit_atomically_and_last_observer_refunds_each_grid() {
    let capabilities = capabilities();
    let layout = EnvironmentLayout::new(&capabilities, [1024, 512], 1024 * 512 * 8).unwrap();
    let recipes = RecipePlan::new(&layout, &capabilities, true, DEFAULT_MAX_EVALUATIONS).unwrap();
    // 冷包不含常驻bank；V1+两grid+十二条新增256B参数行，不影响Ready容量。
    let expected = 12_792_864 + 2 * (32 * 32 * 6 * 16) + 12 * 256 + 120;
    let denied = ResourceBudget::with_initial(expected - 1, 0).0;
    assert!(matches!(
        HdrTickets::plan(&denied, &layout, recipes.slab.bytes, true, true),
        Err(CanvasRenderError::GpuResourceBudgetExceeded { requested_bytes, reserved_bytes: 0, max_bytes, .. })
            if requested_bytes == expected && max_bytes == expected - 1
    ));
    assert_eq!(denied.used_bytes(), 0, "整体拒绝不能遗留任一grid或slab收费");
    let budget = ResourceBudget::with_initial(expected, 0).0;
    let (tickets, bytes) =
        HdrTickets::plan(&budget, &layout, recipes.slab.bytes, true, true).unwrap();
    assert_eq!(bytes, expected);
    assert_eq!(budget.used_bytes(), expected);
    let radiance = tickets.projection_radiance.clone();
    let directions = tickets.projection_directions.clone();
    assert_eq!((radiance.bytes(), directions.bytes()), (98_304, 98_304));
    assert!(!radiance.same_allocation(&directions));
    drop(tickets);
    assert_eq!(
        budget.used_bytes(),
        196_608,
        "观察者仍独立持两项实际分配票据"
    );
    drop(radiance);
    assert_eq!(budget.used_bytes(), 98_304);
    drop(directions);
    assert_eq!(budget.used_bytes(), 0);
}
