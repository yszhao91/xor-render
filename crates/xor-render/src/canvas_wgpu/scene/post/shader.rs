//! 场景/Post共用HDR存储单位定义，并验证完整后处理Shader。
pub(super) fn source() -> String {
    [
        include_str!("../shaders/hdr_units.wgsl"),
        include_str!("../shaders/display_transform.wgsl"),
        include_str!("../../production_post.wgsl"),
        include_str!("spatial_aa.wgsl"),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn production_post_shader_units_parse_and_validate() {
        let source = super::source();
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    }
}
