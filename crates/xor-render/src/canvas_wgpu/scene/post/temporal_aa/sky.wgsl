// 天空无限远方向w0只响应相机旋转；正交沿主天空的均一forward语义，current-only。
fn sky_previous_uv(uv: vec2<f32>) -> vec3<f32> {
    if taa.flags.w == 0u { return vec3<f32>(0.0); }
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = taa.current_inverse_raster_view_projection * vec4<f32>(ndc, 1.0, 1.0);
    let far = taa.current_inverse_raster_view_projection * vec4<f32>(ndc, 0.0, 1.0);
    // 齐次差在无限远far.w=0仍成立，不做两次world point除法。
    let direction = far.xyz * near.w - near.xyz * far.w;
    let previous = taa.previous_raster_view_projection * vec4<f32>(direction, 0.0);
    if !finite3(direction) || !finite(previous.w) || previous.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let previous_uv = vec2<f32>(previous.x / previous.w * 0.5 + 0.5,
        0.5 - previous.y / previous.w * 0.5);
    if !in_view(previous_uv) { return vec3<f32>(0.0); }
    return vec3<f32>(previous_uv, 1.0);
}
