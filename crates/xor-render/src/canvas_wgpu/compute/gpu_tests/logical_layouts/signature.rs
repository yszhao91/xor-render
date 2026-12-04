//! 仅观察原Naga29解析的类型身份；不重算WGSL布局、不代替Core规范化。
pub(super) fn original_s(source: &str) -> (Vec<u32>, u32, u32) {
    let module = wgpu::naga::front::wgsl::parse_str(source).unwrap();
    let (handle, ty) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("S"))
        .unwrap();
    let wgpu::naga::TypeInner::Struct { members, span } = &ty.inner else {
        panic!("必须是原S结构")
    };
    let stride = module
        .types
        .iter()
        .find_map(|(_, ty)| match ty.inner {
            wgpu::naga::TypeInner::Array { base, stride, .. } if base == handle => Some(stride),
            _ => None,
        })
        .unwrap();
    (members.iter().map(|m| m.offset).collect(), *span, stride)
}
