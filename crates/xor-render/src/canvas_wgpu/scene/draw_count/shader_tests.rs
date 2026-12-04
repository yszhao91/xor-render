//! 同生产source拼接的解析/布局合同；实际Count消费由统一ignored GPU合同证明。
use super::compute;
use wgpu::naga;

#[test]
fn production_draw_count_shader_has_six_storage_and_stable_twenty_byte_args() {
    let module = naga::front::wgsl::parse_str(&compute::source()).unwrap();
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    let mut layout = naga::proc::Layouter::default();
    layout.update(module.to_ctx()).unwrap();
    for (name, expected) in [("DrawCountArgs", 20), ("DrawCountParams", 112)] {
        let (handle, _) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap();
        assert_eq!(layout[handle].size, expected);
    }
    assert_eq!(
        module
            .global_variables
            .iter()
            .filter(|(_, value)| matches!(value.space, naga::AddressSpace::Storage { .. }))
            .count(),
        6
    );
    assert_eq!(
        module
            .entry_points
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["classify_scan", "scan_levels", "scatter_arguments"]
    );
    assert!(
        module
            .entry_points
            .iter()
            .all(|entry| entry.workgroup_size == [64, 1, 1])
    );
}
