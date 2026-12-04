//! Shader 验证覆盖四个实际 Compute 入口；二维分派不得漏掉工作组边界尾部。
#[test]
fn compute_shader_and_dispatch_cover_large_tails() {
    let source = super::shader_source::source(false);
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    assert_eq!(module.entry_points.len(), 4);
    for items in [
        1, 63, 64, 65, 65535, 65536, 65537, 4_194_241, 4_194_305, 8_000_001,
    ] {
        let (x, y) = super::execution::dispatch(items, 65535);
        assert!(x <= 65535 && y <= 65535);
        assert!(u64::from(x) * u64::from(y) * 64 >= u64::from(items));
    }
}

#[test]
fn assembled_shader_uses_actual32_byte_metadata_and176_byte_params() {
    let module = wgpu::naga::front::wgsl::parse_str(&super::shader_source::source(false)).unwrap();
    for (name, bytes) in [("ObjectMeta", 48), ("Params", 176)] {
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap();
        let wgpu::naga::TypeInner::Struct { span, .. } = &ty.inner else {
            panic!("实际ABI必须是struct")
        };
        assert_eq!(*span, bytes);
    }
}
