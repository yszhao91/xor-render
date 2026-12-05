use super::super::{LodCapabilities, LodCatalogInput, LodResourcePlan, layout::LodLayout};
use super::{fixture, plan};

#[test]
fn exact_layout_budget_accepts_and_one_byte_less_rejects_without_device() {
    let (sources, errors, bins) = fixture();
    let expected = plan(&sources, &errors, &bins).unwrap().capacity_bytes;
    let build = |budget| {
        LodResourcePlan::new(
            &wgpu::Limits::default(),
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
            &crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(budget, 0).0,
        )
    };
    assert!(build(expected).is_ok());
    assert!(build(expected - 1).is_err());
}

#[test]
fn full_candidate_whole_binding_is_checked_instead_of_source_count() {
    // 历史1536B先被拒；完整candidate绑定仍须保留独立检查，不能仅检查selected。
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 575,
        ..Default::default()
    };
    assert!(LodLayout::new(&limits, [3, 3, 3, 9], u64::MAX).is_err());
}

#[test]
fn candidate_u32_viewspace_and_2d_dispatch_limits_are_checked() {
    let limits = wgpu::Limits::default();
    assert!(LodLayout::new(&limits, [1, 1, 1, u64::from(u32::MAX) / 16 + 1], u64::MAX).is_err());
    let limits = wgpu::Limits {
        max_compute_workgroups_per_dimension: 1,
        ..Default::default()
    };
    assert!(LodLayout::new(&limits, [3, 3, 3, 65], u64::MAX).is_err());
}

#[test]
fn uniform_binding_and_absolute_dynamic_offsets_are_preflighted() {
    let limits = wgpu::Limits {
        max_uniform_buffer_binding_size: 223,
        ..Default::default()
    };
    assert!(LodLayout::new(&limits, [0; 4], u64::MAX).is_err());
    let limits = wgpu::Limits {
        min_uniform_buffer_offset_alignment: 3,
        ..Default::default()
    };
    assert!(LodLayout::new(&limits, [0; 4], u64::MAX).is_err());
}

#[test]
fn requested_capabilities_reject_missing_count_storage_and_gl() {
    let limits = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 8,
        max_bindings_per_bind_group: 10,
        ..Default::default()
    };
    assert!(LodCapabilities::from_limits(&limits, wgpu::Backend::Vulkan, true).supported());
    assert!(!LodCapabilities::from_limits(&limits, wgpu::Backend::Vulkan, false).supported());
    assert!(!LodCapabilities::from_limits(&limits, wgpu::Backend::Gl, true).supported());
    let limits = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 7,
        ..limits
    };
    assert!(!LodCapabilities::from_limits(&limits, wgpu::Backend::Dx12, true).supported());
}

#[test]
fn actual_scan_workgroup_memory_is_required_before_pipeline_creation() {
    let limits = wgpu::Limits {
        max_storage_buffers_per_shader_stage: 8,
        max_bindings_per_bind_group: 10,
        max_compute_workgroup_storage_size: 256,
        ..Default::default()
    };
    assert!(LodCapabilities::from_limits(&limits, wgpu::Backend::Vulkan, true).supported());
    let insufficient = wgpu::Limits {
        max_compute_workgroup_storage_size: 255,
        ..limits
    };
    assert!(!LodCapabilities::from_limits(&insufficient, wgpu::Backend::Vulkan, true).supported());
}
