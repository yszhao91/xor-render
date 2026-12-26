// 同帧屏幕空间一次漫反射。输入是线性 HDR，世界长度为 m，不读历史颜色。
@group(0) @binding(11) var indirect_normal: texture_2d<f32>;

fn bounce_world(pixel: vec2<i32>, depth: f32) -> vec3<f32> {
    let uv = local_uv(vec2<f32>(pixel) + 0.5);
    let h = taa.current_inverse_raster_view_projection
        * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    return h.xyz / h.w;
}

// 端点通过双侧余弦后再测屏幕中点，避免从栏杆、树干等遮挡物后串光。
// 同一光栅视图中的 NDC 深度沿屏幕线段线性变化；反向 Z 越大越近。以 m 判定厚度。
fn bounce_visibility(pixel: vec2<i32>, q: vec2<i32>, a: f32, b: f32, tolerance: f32) -> f32 {
    let span = vec2<f32>(q - pixel);
    let len2 = dot(span, span);
    if len2 < 9.0 { return 1.0; }
    let mid = (pixel + q) / 2;
    let t = dot(vec2<f32>(mid - pixel), span) / len2;
    let ray_depth = mix(a, b, t);
    let barrier = textureLoad(current_depth, mid, 0).x;
    if barrier <= ray_depth { return 1.0; }
    let gap = distance(bounce_world(mid, barrier), bounce_world(mid, ray_depth));
    if !finite(gap) { return 0.0; }
    return 1.0 - smoothstep(tolerance, 2.0 * tolerance, gap);
}

fn bounce(pixel: vec2<i32>, direct: vec3<f32>) -> vec3<f32> {
    let zero = vec3<f32>(0.0);
    let nr = textureLoad(indirect_normal, pixel, 0);
    if dot(nr.xyz, nr.xyz) < 0.25 || nr.w <= 0.12
        || textureLoad(reactive_mask, pixel, 0).x > 0.0 { return zero; }
    let depth = textureLoad(current_depth, pixel, 0).x;
    let p = bounce_world(pixel, depth);
    let spacing = distance(p, bounce_world(pixel + vec2<i32>(1, 0), depth));
    if !finite3(p) || !finite(spacing) || spacing <= 0.0 { return zero; }
    // 半径 1.6 m。极近处限制屏幕足迹，远处不足两像素时平滑退出。
    let radius = 1.6;
    let footprint = min(96.0, radius / spacing);
    if footprint <= 1.0 { return zero; }
    let n = normalize(nr.xyz);
    let bias = max(0.012, 0.18 * spacing);
    // 固定金角螺旋，内圈密采。方向随像素确定，不消费帧序，避免静止机位闪烁。
    let angle = 6.2831853 * fract(dot(vec2<f32>(pixel), vec2(0.7548777, 0.5698403)));
    var ray = vec2(cos(angle), sin(angle));
    var sum = zero;
    for (var i = 0; i < 16; i++) {
        let step_px = max(1.0, footprint * (f32(i) + 0.5) / 16.0);
        let q = pixel + vec2<i32>(round(ray * step_px));
        ray = vec2(-0.737369 * ray.x - 0.675490 * ray.y, 0.675490 * ray.x - 0.737369 * ray.y);
        // 禁止边缘重复采样及跨视口取色。无覆盖、工具线、透明叠加均不作为光源。
        if any(current_pixel(q) != q) { continue; }
        let source_depth = textureLoad(current_depth, q, 0).x;
        let delta = bounce_world(q, source_depth) - p;
        let d2 = dot(delta, delta);
        if !(d2 > bias * bias && d2 < radius * radius) { continue; }
        // 双侧余弦约束，背离或共面的邻点没有贡献。二次窗让距离截断连续。
        // 先用深度与接收方向排除背后及共面样本，跳过其余法线、遮罩和颜色读取。
        let receiver = dot(n, delta) - bias;
        if receiver <= 0.0 { continue; }
        let m = textureLoad(indirect_normal, q, 0).xyz;
        if dot(m, m) < 0.25 || textureLoad(reactive_mask, q, 0).x > 0.0 { continue; }
        let facing = receiver * max(0.0, -dot(normalize(m), delta));
        if facing <= 0.0 { continue; }
        let visibility = bounce_visibility(pixel, q, depth, source_depth, max(2.0 * bias, 1.5 * spacing));
        if visibility <= 0.0 { continue; }
        let radiance = textureLoad(current_color, q, 0).rgb;
        if !finite3(radiance) { continue; }
        let falloff = 1.0 - d2 / (radius * radius);
        let peak = max(radiance.r, max(radiance.g, radiance.b));
        sum += max(zero, radiance) * (visibility * facing / d2 * falloff * falloff / max(1.0, peak / (8.0 * HDR_STORAGE_SCALE)));
    }
    // 前向路径没有独立反照率附件。用当前色度近似接收面，限制镜面与高亮泄漏。
    let tint = clamp(direct / max(0.01 * HDR_STORAGE_SCALE, ycocg(direct).x), zero, vec3<f32>(1.25));
    let weight = smoothstep(0.12, 0.6, nr.w) * smoothstep(1.0, 3.0, footprint);
    let result = sum * tint * (0.7 / 16.0 * weight);
    return min(result, max(zero, vec3<f32>(HDR_STORAGE_MAX) - direct));
}
