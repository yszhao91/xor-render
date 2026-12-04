// 场景工具色和Post共用唯一显示曲线；保留原ACES拟合表达式顺序。
fn aces(color: vec3<f32>) -> vec3<f32> {
    let a = 2.51; let b = 0.03; let c = 2.43; let d = 0.59; let e = 0.14;
    return clamp((color * (a * color + b)) / (color * (c * color + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}
fn display_transform(color: vec3<f32>, exposure: f32, reinhard: bool) -> vec3<f32> {
    let exposed = color * exp2(exposure);
    if reinhard { return exposed / (vec3<f32>(1.0) + exposed); }
    return aces(exposed);
}
