//! 容量先于分配检查；CPU契约和Shader静态验证不能替代真实GPU结果。
use super::{ClusterError, ClusterPlan, MAX_TILE_ATOMIC_WRITES};

#[test]
fn light_tile_plan_covers_empty_small_and_many_lights_without_per_tile_truncation() {
    let limits = wgpu::Limits::default();
    for count in [0, 1, 4, 5, 31, 32, 33, 1024, 1025] {
        let plan = ClusterPlan::new(&limits, 65, 63, count, u64::MAX).unwrap();
        assert_eq!((plan.tiles_x, plan.tiles_y), (3, 2));
        assert_eq!(plan.words, count.div_ceil(32));
        assert_eq!(plan.mask_bytes, (6 * u64::from(plan.words) * 4).max(4));
        assert_eq!(plan.resident_bytes, plan.mask_bytes + 160);
    }
}

#[test]
fn light_tile_plan_rejects_zero_views_binding_limits_and_integer_overflow() {
    let limits = wgpu::Limits::default();
    assert_eq!(
        ClusterPlan::new(&limits, 0, 64, 4, u64::MAX),
        Err(ClusterError::InvalidView)
    );
    assert_eq!(
        ClusterPlan::new(&limits, 64, 0, 4, u64::MAX),
        Err(ClusterError::InvalidView)
    );
    assert_eq!(
        ClusterPlan::new(&limits, u32::MAX, u32::MAX, u32::MAX, u64::MAX),
        Err(ClusterError::Capacity)
    );
    let mut low = limits;
    low.max_storage_buffer_binding_size = 256;
    assert!(ClusterPlan::new(&low, 64, 64, 4, u64::MAX).is_ok());
    assert_eq!(
        ClusterPlan::new(&low, 64, 64, 5, u64::MAX),
        Err(ClusterError::Capacity)
    );
}

#[test]
fn light_tile_plan_budget_rejection_does_not_prevent_next_valid_plan() {
    let limits = wgpu::Limits::default();
    let expected = ClusterPlan::new(&limits, 1920, 1080, 1024, u64::MAX).unwrap();
    assert_eq!(
        ClusterPlan::new(&limits, 1920, 1080, 1024, expected.resident_bytes - 1),
        Err(ClusterError::Budget)
    );
    assert_eq!(
        ClusterPlan::new(&limits, 1920, 1080, 1024, expected.resident_bytes),
        Ok(expected)
    );
}

#[test]
fn light_tile_work_budget_rejects_dense_overload_before_allocation_without_truncating() {
    let limits = wgpu::Limits::default();
    let allowed = ClusterPlan::new(&limits, 4096, 4096, 4096, u64::MAX).unwrap();
    assert_eq!(allowed.worst_case_writes, MAX_TILE_ATOMIC_WRITES);
    assert_eq!(
        ClusterPlan::new(&limits, 4096, 4096, 4097, u64::MAX),
        Err(ClusterError::WorkBudget)
    );
    assert_eq!(
        ClusterPlan::new(&limits, 4096, 4096, 4096, u64::MAX),
        Ok(allowed)
    );
}

#[test]
fn light_tile_dispatch_has_bounded_two_dimensional_tail_and_capacity_rejection() {
    let limits = wgpu::Limits {
        max_compute_workgroups_per_dimension: 8,
        ..Default::default()
    };
    for count in [0, 1, 64, 65, 511, 512, 513, 1024, 1025, 4096] {
        let plan = ClusterPlan::new(&limits, 32, 32, count, u64::MAX).unwrap();
        assert!(plan.dispatch[0] <= 8 && plan.dispatch[1] <= 8);
        assert!(u64::from(plan.dispatch[0]) * u64::from(plan.dispatch[1]) * 64 >= u64::from(count));
    }
    assert_eq!(
        ClusterPlan::new(&limits, 32, 32, 4097, u64::MAX),
        Err(ClusterError::Capacity)
    );
}

#[test]
fn light_tile_plan_checks_compute_and_fragment_support_independently_of_native_name() {
    for limits in [
        wgpu::Limits {
            max_storage_buffers_per_shader_stage: 2,
            ..Default::default()
        },
        wgpu::Limits {
            max_bindings_per_bind_group: 6,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_workgroup_size_x: 63,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_invocations_per_workgroup: 63,
            ..Default::default()
        },
        wgpu::Limits {
            max_compute_workgroups_per_dimension: 0,
            ..Default::default()
        },
        wgpu::Limits {
            max_uniform_buffer_binding_size: 159,
            ..Default::default()
        },
    ] {
        assert_eq!(
            ClusterPlan::new(&limits, 64, 64, 4, u64::MAX),
            Err(ClusterError::Unsupported)
        );
    }
}

#[test]
fn light_tile_shader_parses_and_validates_the_real_atomic_compute_entry() {
    let source = super::compute::shader_source();
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    assert_eq!(module.entry_points.len(), 1);
    assert_eq!(module.entry_points[0].name, "build_light_tiles");
}
