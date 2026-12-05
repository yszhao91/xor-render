// 两档世界反照率调制共用地表值噪声；由像素足迹连续衰减至均值，无新增纹理请求。
fn ag_terrain_color_variation(color: vec3<f32>, p: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>,
    scales: vec2<f32>, strengths: vec2<f32>) -> vec3<f32> {
    let footprint = max(length(dx), length(dy)) / scales;
    let strength = strengths * (vec2<f32>(1.0) - smoothstep(vec2<f32>(0.25), vec2<f32>(1.0), footprint));
    let macro_p = vec2<f32>(0.8*p.x - 0.6*p.y, 0.6*p.x + 0.8*p.y);
    let noise = 2.0 * vec2<f32>(ag_noise(p/scales.x), ag_noise(macro_p/scales.y+vec2<f32>(37.0,91.0))) - vec2<f32>(1.0);
    return clamp(color * (1.0 + noise.x * strength.x) * (1.0 + noise.y * strength.y),
        vec3<f32>(0.0), vec3<f32>(1.0));
}
