//! 所有主图族在作者图/光学组合完成后收敛；不改变中间组合器的原标记。
pub(in crate::canvas_wgpu::scene) fn finalize(source: &str) -> String {
    let glass = source.contains("    lit += screen_transmission(");
    let mut result = source.to_owned();
    if glass {
        // 透射项已经采到带雾背景；coat/sheen权重保原组合，不能再乘近端T。
        result = result.replace(
            "    lit += screen_transmission(",
            "    let fog_transport = screen_transmission(",
        );
        result = result.replace(
            "encode_hdr(lit)",
            "encode_hdr(fog_surface_color(lit,input)+fog_transport)",
        );
    } else {
        result = result.replace(
            "encode_hdr(lit)",
            "encode_hdr(fog_surface_color(lit,input))",
        );
    }
    result.replace(
        "debug_tool_color(base + emissive)",
        "debug_tool_color(fog_surface_color(base + emissive,input))",
    )
}
/// 粒子只乘透过率，不在每张加法sprite上重复叠散射亮度。
pub(in crate::canvas_wgpu::scene) fn particle_source() -> String {
    [
        include_str!("../shaders/height_fog_math.wgsl"),
        include_str!("../particles/draw.wgsl"),
    ]
    .join("\n")
}
