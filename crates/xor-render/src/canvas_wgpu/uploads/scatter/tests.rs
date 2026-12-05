//! Shader 静态合同不能代替真实设备回读，专项另行执行。
#[test]
fn packed_field_scatter_shader_validates() {
    let module = wgpu::naga::front::wgsl::parse_str(include_str!("write_updates.wgsl")).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(module.entry_points[0].name, "scatter_updates");
}
