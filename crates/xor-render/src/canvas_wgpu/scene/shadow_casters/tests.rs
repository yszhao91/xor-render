//! 少量合并的纯布局/Naga合同；只证明准入和组装，不冒称实际GPU通过。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceBudget;

#[test]
fn caster_parameters_layout_alias_and_original_budget_are_closed() {
    assert_eq!(std::mem::size_of::<params::CasterParams>(), 176);
    let limits = wgpu::Limits::default();
    for mode in [
        IndirectIndexMode::default(),
        IndirectIndexMode::GlobalFirstInstance,
    ] {
        let layout = layout::CasterLayout::new(&limits, 5, 3, 2, 1, mode).unwrap();
        assert_eq!(layout.sizes[VISIBLE], 40);
        assert_eq!(layout.sizes[ARGS], 240);
        assert_eq!(layout.sizes[CATALOG], 96);
        assert_eq!(
            layout.sizes[BASES],
            if mode.global_first_instance() {
                16
            } else {
                6 * layout.stride
            }
        );
        assert!(
            layout::CasterLayout::new(&limits, u64::from(u32::MAX) / 2 + 1, 1, 2, 1, mode).is_err()
        );
        assert!(layout::CasterLayout::new(&limits, u64::from(u32::MAX), 1, 1, 1, mode).is_err());
    }
    let cascades =
        layout::CasterLayout::new(&limits, 5, 3, 16, 4, IndirectIndexMode::GlobalFirstInstance)
            .unwrap();
    assert_eq!(
        (cascades.families, cascades.cascades, cascades.routes),
        (16, 4, 64)
    );
    assert_eq!(cascades.sizes[VISIBLE], 5 * 64 * 4);
    assert_eq!(cascades.sizes[ARGS], 3 * 64 * 40);
    assert!(layout::CasterLayout::new(&limits, 1, 1, 1, 3, IndirectIndexMode::default()).is_err());
    let mut invalid = limits.clone();
    invalid.min_uniform_buffer_offset_alignment = 0;
    assert!(layout::CasterLayout::new(&invalid, 1, 1, 2, 1, IndirectIndexMode::default()).is_err());
    assert!(layout::CasterLayout::new(&limits, 1, 1, 17, 1, IndirectIndexMode::default()).is_err());
    let (budget, seed) = ResourceBudget::with_initial(64, 4);
    assert!(budget.reserve(61).is_err());
    assert_eq!(budget.used_bytes(), 4);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);
}

#[test]
fn actual_caster_compute_and_both_shadow_entries_validate_same_policy() {
    let source = super::super::visibility::shader_source::source(false);
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    assert!(source.contains("override SHADOW_CASTERS: bool = false"));
    for function in ["main_visible", "shadow_visible", "shadow_flags_valid"] {
        assert!(
            module
                .functions
                .iter()
                .any(|(_, f)| f.name.as_deref() == Some(function))
        );
    }
    let source = super::super::pipeline::shader_source(true);
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    for entry in [
        "vs_shadow",
        "vs_shadow_mask",
        "vs_shadow_visible",
        "vs_shadow_mask_visible",
    ] {
        assert!(module.entry_points.iter().any(|e| e.name == entry));
    }
}
