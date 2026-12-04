// 不新建材质/附件：真实主FS在完成采样和Mask后显示其实际输入。
fn debug_view_mode() -> u32 { return scene.depth_grid.w & 7u; }
fn debug_tool_color(color: vec3<f32>) -> vec3<f32> {
    if debug_view_mode() == 0u { return color; }
    // 工具保持显示色与作者曝光/曲线；数据模式统一不保留Bloom光晕。
    return display_transform(clamp_hdr_storage(color * HDR_STORAGE_SCALE) / HDR_STORAGE_SCALE, scene.shadow_params.w,
        (scene.depth_grid.w & 8u) != 0u);
}
fn debug_surface_color(input: SceneOutput, material: MaterialParams, sampled: vec4<f32>,
    normal: vec3<f32>, sampled_pbr: vec4<f32>, occlusion: f32) -> vec3<f32> {
    let mode = debug_view_mode();
    if mode == 1u { return vec3<f32>(clamp(input.position.z, 0.0, 1.0)); }
    if mode == 2u { return normal * 0.5 + vec3<f32>(0.5); }
    if mode == 3u { return material_reflectance(input.color.rgb, material.base_color.rgb, sampled.rgb); }
    if mode == 4u { return vec3<f32>(clamp(material.pbr.x * sampled_pbr.b, 0.0, 1.0)); }
    if mode == 5u { return vec3<f32>(clamp(material.pbr.y * sampled_pbr.g, 0.0, 1.0)); }
    return vec3<f32>(clamp(occlusion, 0.0, 1.0));
}
