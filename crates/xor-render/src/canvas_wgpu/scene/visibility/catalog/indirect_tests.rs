//! global/legacy两种实际纯目录计划必须只改变bases，不改变目录/扫描/空间树合同。
use super::{layout::VisibilityLayout, plan::VisibilityMeshPlan, tests::fixture};
use crate::canvas_wgpu::{resource_budget::ResourceBudget, scene::visibility::IndirectIndexMode};

#[test]
fn global_visibility_plan_admits_real_sixteen_byte_base_and_keeps_other_descriptors() {
    for count in [0, 1, 65, 257] {
        for spatial in [false, true] {
            let (bounds, mesh) = fixture(count);
            let legacy = VisibilityMeshPlan::new(
                &wgpu::Limits::default(),
                &mesh,
                &bounds,
                256,
                u64::MAX,
                spatial,
            )
            .unwrap();
            let global = VisibilityMeshPlan::new_with_mode(
                &wgpu::Limits::default(),
                &mesh,
                &bounds,
                256,
                u64::MAX,
                spatial,
                IndirectIndexMode::GlobalFirstInstance,
            )
            .unwrap();
            assert_eq!(global.bases, [0; 16]);
            assert_eq!(global.layout.sizes[..3], legacy.layout.sizes[..3]);
            assert_eq!(global.catalog, legacy.catalog);
            assert_eq!(global.stages, legacy.stages);
            assert_eq!(global.layout.scan.levels, legacy.layout.scan.levels);
            assert_eq!(global.layout.params_bytes, legacy.layout.params_bytes);
            assert_eq!(global.layout.selector_bytes, legacy.layout.selector_bytes);
            assert_eq!(
                global.tree.as_ref().map(|t| t.gpu_bytes()),
                legacy.tree.as_ref().map(|t| t.gpu_bytes())
            );
            assert_eq!(
                global.capacity_bytes,
                legacy.capacity_bytes - legacy.layout.sizes[3] + 16
            );
            let capacity = global.capacity_bytes;
            let (budget, params) = ResourceBudget::with_initial(capacity, 4096);
            let admitted = global.admit(&budget).unwrap();
            assert_eq!(admitted.leases.directory.bases.bytes(), 16);
            assert_eq!(budget.used_bytes(), capacity);
            let old_base_owner = admitted.leases.directory.bases.clone();
            drop(admitted);
            assert_eq!(budget.used_bytes(), 4096 + 16);
            drop(old_base_owner);
            drop(params);
            assert_eq!(budget.used_bytes(), 0);
        }
    }
}

#[test]
fn global_visibility_still_rejects_u32_visible_address_space_before_buffer_limits() {
    let error = VisibilityLayout::new_with_mode(
        &wgpu::Limits::default(),
        u64::from(u32::MAX) / crate::canvas_wgpu::scene::MAX_VIEWPORTS as u64 + 1,
        1,
        256,
        IndirectIndexMode::GlobalFirstInstance,
    )
    .err()
    .unwrap();
    assert!(matches!(
        error,
        crate::canvas_wgpu::CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "GPU 可见索引 u32 空间",
            ..
        }
    ));
}
