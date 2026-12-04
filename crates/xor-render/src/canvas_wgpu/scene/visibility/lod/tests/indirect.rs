//! 实际LOD plan的十一descriptor与全活收费；global模式只缩小bases这一分配。
use super::super::{LodCatalogInput, LodResourcePlan, layout::LodLayout};
use super::{fixture, plan};
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::visibility::IndirectIndexMode};

#[test]
fn global_lod_layout_preserves_candidate_params_history_and_charges_small_real_base() {
    let limits = wgpu::Limits::default();
    for counts in [[0; 4], [3, 3, 3, 9], [257, 6, 17, 1542]] {
        let legacy = LodLayout::new(&limits, counts, u64::MAX).unwrap();
        let global = LodLayout::new_with_mode(
            &limits,
            counts,
            u64::MAX,
            IndirectIndexMode::GlobalFirstInstance,
        )
        .unwrap();
        assert_eq!(global.sizes[6], 16);
        for index in (0..11).filter(|index| *index != 6) {
            assert_eq!(global.sizes[index], legacy.sizes[index]);
        }
        assert_eq!(global.stride, legacy.stride);
        assert_eq!(global.scan.levels, legacy.scan.levels);
        assert_eq!(
            global.capacity_bytes,
            legacy.capacity_bytes - legacy.sizes[6] + 16
        );
    }
    let (sources, errors, bins) = fixture();
    let legacy = plan(&sources, &errors, &bins).unwrap();
    let build = |budget: &ResourceBudget| {
        LodResourcePlan::new_with_mode(
            &limits,
            LodCatalogInput {
                terrain_choices: &[],
                sources: &sources,
                errors: &errors,
                bins: &bins,
                pages: &[crate::canvas_wgpu::scene::mesh::GeometryPageExtent {
                    vertices: 3,
                    indices: 160,
                }],
            },
            budget,
            IndirectIndexMode::GlobalFirstInstance,
        )
    };
    let global = build(&ResourceBudget::with_initial(u64::MAX, 0).0).unwrap();
    assert_eq!(global.catalog, legacy.catalog);
    assert_eq!(global.base_batches, legacy.base_batches);
    let capacity = global.capacity_bytes;
    assert_eq!(global.leases[6].bytes(), 16);
    assert_eq!(
        global.leases.each_ref().map(|lease| lease.bytes()),
        global.layout.sizes
    );
    let (budget, _) = ResourceBudget::with_initial(capacity * 2, 0);
    let first = build(&budget).unwrap();
    let second = build(&budget).unwrap();
    assert_eq!(budget.used_bytes(), capacity * 2);
    assert!(
        build(&budget).is_err(),
        "live旧目录不能被16B新bases绕过准入"
    );
    assert_eq!(budget.used_bytes(), capacity * 2);
    let retained = first.leases[6].clone();
    drop(first);
    assert_eq!(budget.used_bytes(), capacity + 16);
    assert!(build(&budget).is_err(), "最后一个真实bases别名仍在收费");
    drop(retained);
    let next = build(&budget).unwrap();
    assert_eq!(budget.used_bytes(), capacity * 2);
    drop(second);
    drop(next);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn global_lod_still_rejects_u32_candidate_addresses_before_buffer_limits() {
    let error = LodLayout::new_with_mode(
        &wgpu::Limits::default(),
        [
            1,
            1,
            1,
            u64::from(u32::MAX) / crate::canvas_wgpu::scene::MAX_VIEWPORTS as u64 + 1,
        ],
        u64::MAX,
        IndirectIndexMode::GlobalFirstInstance,
    )
    .err()
    .unwrap();
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "GPU LOD candidate×view",
            ..
        }
    ));
}
