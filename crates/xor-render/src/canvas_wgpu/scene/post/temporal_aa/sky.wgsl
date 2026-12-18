// 天空无限远方向w0只响应相机旋转；正交沿主天空的均一forward语义，current-only。
fn sky_previous_uv(uv: vec2<f32>) -> vec3<f32> {
    if taa.flags.w == 0u { return vec3<f32>(0.0); }
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = taa.current_inverse_raster_view_projection * vec4<f32>(ndc, 1.0, 1.0);
    let far = taa.current_inverse_raster_view_projection * vec4<f32>(ndc, 0.0, 1.0);
    // 齐次差在无限远far.w=0仍成立，不做两次world point除法。
    let direction = far.xyz * near.w - near.xyz * far.w;
    var world=vec4<f32>(direction,0.0);
    if taa.flags.w==2u {
        // 单层中面近似云团深度。未穿过中面或超过积分远界时只使用旋转。
        let ray=normalize(direction);
        let height=taa.current_host.w-taa.current_host.y;
        if abs(ray.y)>0.00001 && height*ray.y>0.0 && abs(height)<50000.0*abs(ray.y) {
            world=vec4<f32>(taa.current_host.xyz+ray*(height/ray.y)+taa.previous_host.xyz,1.0);
        }
    }
    let previous = taa.previous_raster_view_projection * world;
    if !finite3(direction) || !finite(previous.w) || previous.w <= 0.0 {
        return vec3<f32>(0.0);
    }
    let previous_uv = vec2<f32>(previous.x / previous.w * 0.5 + 0.5,
        0.5 - previous.y / previous.w * 0.5);
    if !in_view(previous_uv) { return vec3<f32>(0.0); }
    return vec3<f32>(previous_uv, 1.0);
}
