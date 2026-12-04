// 几何法线屏幕带宽近似，来源Unity Graphics17.0.3 Conventional NormalFiltering。
// GGX未截断尾没有有限真实方差；本量是有界过滤核，不冒充精确物理卷积。
fn geometric_specular_variance(geometry_normal: vec3<f32>) -> f32 {
    // Scene参数在一个draw内一致；关闭/CAD避免额外导数，仍须在所有discard前调用。
    if scene.viewport_origin.z == 0.0 || scene.viewport_origin.w == 0.0 {
        return 0.0;
    }
    let n = stable_normalize(geometry_normal, vec3<f32>(0.0, 1.0, 0.0));
    let dx = dpdx(n);
    let dy = dpdy(n);
    return scene.viewport_origin.z * (dot(dx, dx) + dot(dy, dy));
}

fn filtered_specular_roughness(perceptual_roughness: f32, variance: f32) -> f32 {
    let kernel = min(2.0 * variance, scene.viewport_origin.w * scene.viewport_origin.w);
    // 原r已经按作者域clamp到[.04,1]；零核精确返回，保持默认/平面原图identity。
    if kernel == 0.0 { return perceptual_roughness; }
    let alpha = perceptual_roughness * perceptual_roughness;
    return sqrt(sqrt(min(1.0, alpha * alpha + kernel)));
}
