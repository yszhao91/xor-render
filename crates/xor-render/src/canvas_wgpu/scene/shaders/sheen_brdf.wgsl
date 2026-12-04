// 固定 Khronos SampleRenderer cc27919：Charlie 与数值 V_Sheen 共用一套 roughness。
// E LUT 和环境归一卷积也包含此叶，不能换成 Ashikhmin 后沿用同能量表。
const SHEEN_PI: f32 = 3.141592653589793;
fn sheen_alpha(roughness: f32) -> f32 {
    let r = max(roughness, 1e-6);
    return r * r;
}
fn sheen_distribution(no_h: f32, roughness: f32) -> f32 {
    let inv_alpha = 1.0 / sheen_alpha(roughness);
    let h = clamp(no_h, 0.0, 1.0);
    return (2.0 + inv_alpha) * pow(max(0.0, 1.0 - h * h), 0.5 * inv_alpha)
        / (2.0 * SHEEN_PI);
}
fn sheen_lambda_helper(x: f32, alpha: f32) -> f32 {
    let q = (1.0 - alpha) * (1.0 - alpha);
    let a = mix(21.5473, 25.3245, q);
    let b = mix(3.82987, 3.32435, q);
    let c = mix(0.19823, 0.16801, q);
    let d = mix(-1.97760, -1.27393, q);
    let e = mix(-4.32054, -4.85967, q);
    return a / (1.0 + b * pow(x, c)) + d * x + e;
}
fn sheen_lambda(no_x: f32, alpha: f32) -> f32 {
    if no_x < 0.5 { return exp(sheen_lambda_helper(no_x, alpha)); }
    return exp(2.0 * sheen_lambda_helper(0.5, alpha)
        - sheen_lambda_helper(1.0 - no_x, alpha));
}
fn sheen_visibility(no_v: f32, no_l: f32, roughness: f32) -> f32 {
    if no_v <= 0.0 || no_l <= 0.0 { return 0.0; }
    let v = min(no_v, 1.0);
    let l = min(no_l, 1.0);
    let alpha = sheen_alpha(roughness);
    return clamp(1.0 / ((1.0 + sheen_lambda(v, alpha) + sheen_lambda(l, alpha))
        * 4.0 * v * l), 0.0, 1.0);
}
fn sheen_energy_uv(no_v: f32, roughness: f32) -> vec2<f32> {
    return clamp(vec2<f32>(no_v, roughness), vec2<f32>(0.0), vec2<f32>(1.0));
}
fn sheen_prefilter_lod(roughness: f32) -> f32 {
    return sqrt(clamp(roughness, 0.0, 1.0)) * 7.0;
}
