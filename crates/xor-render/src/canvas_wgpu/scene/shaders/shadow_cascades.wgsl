// 正交级联的接收平面深度斜率：逆转置法线不受每级半径/深度范围影响。
// 法线来自实际三角形，不能用法线贴图伪造接收几何。退化/掠射平面保留原偏移。
fn cascade_depth_gradient(matrix: mat4x4<f32>, normal: vec3<f32>) -> vec2<f32> {
    let x = vec3<f32>(matrix[0].x, matrix[1].x, matrix[2].x);
    let y = vec3<f32>(matrix[0].y, matrix[1].y, matrix[2].y);
    let z = vec3<f32>(matrix[0].z, matrix[1].z, matrix[2].z);
    let plane = vec3<f32>(dot(normal, x) / dot(x, x),
        dot(normal, y) / dot(y, y), dot(normal, z) / dot(z, z));
    if abs(plane.z) <= 0.00001 * length(plane) { return vec2<f32>(0.0); }
    // NDC x/y到纹理UV有2倍尺度，UV的y向下。
    return vec2<f32>(-2.0 * plane.x, 2.0 * plane.y) / plane.z;
}

// 每级9次PCF，过渡最多两个相邻级；没有隐式导数或跨数组反馈。
fn cascade_visibility(world: vec3<f32>, normal: vec3<f32>, light: vec3<f32>,
    cascade: u32) -> f32 {
    let bias = shadow_csm.bias_texel[cascade];
    let grazing = 1.0 - clamp(dot(normal, light), 0.0, 1.0);
    let receiver = world + normal * (bias.x * bias.z * grazing);
    let clip = shadow_csm.light_view_projections[cascade] * vec4<f32>(receiver, 1.0);
    if clip.w <= 0.0 { return 1.0; }
    let ndc = clip.xyz / clip.w;
    let uv = ndc.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))
        || ndc.z < 0.0 || ndc.z > 1.0 { return 1.0; }
    let texel = 1.0 / f32(shadow_csm.counts.y);
    let lower = vec2<f32>(0.5 * texel);
    let upper = vec2<f32>(1.0) - lower;
    let gradient = cascade_depth_gradient(shadow_csm.light_view_projections[cascade], normal);
    // 每个邻居比较同一几何平面的对应深度，避免统一深度制造斜面自阴影条纹。
    // 硬件线性比较的4个子采样仍需覆盖最多1 texel；作者偏移继续处理量化误差。
    let depth = ndc.z - bias.x * bias.y * bias.w
        - texel * dot(abs(gradient), vec2<f32>(1.0));
    var visibility = 0.0;
    for (var y: i32 = -1; y <= 1; y += 1) {
        for (var x: i32 = -1; x <= 1; x += 1) {
            let tap = clamp(uv + vec2<f32>(f32(x), f32(y)) * texel, lower, upper);
            visibility += textureSampleCompareLevel(directional_shadow,
                shadow_sampler, tap, i32(cascade), depth + dot(tap - uv, gradient));
        }
    }
    return visibility / 9.0;
}

fn shadow_visibility(world: vec3<f32>, normal: vec3<f32>, light: vec3<f32>) -> f32 {
    if scene.shadow_params.x < 0.5 { return 1.0; }
    let depth = dot(world - scene.camera_position.xyz, shadow_csm.camera_forward.xyz);
    if depth < shadow_csm.fade.z || depth > shadow_csm.fade.x { return 1.0; }
    let count = shadow_csm.counts.x;
    var cascade = 0u;
    while cascade + 1u < count && depth > shadow_csm.split_far[cascade] {
        cascade += 1u;
    }
    var visibility = cascade_visibility(world, normal, light, cascade);
    if cascade + 1u < count {
        let start = shadow_csm.blend_start[cascade];
        let end = shadow_csm.split_far[cascade];
        if end > start && depth >= start {
            let next = cascade_visibility(world, normal, light, cascade + 1u);
            visibility = mix(visibility, next, clamp((depth - start) / (end - start), 0.0, 1.0));
        }
    }
    let fade_span = shadow_csm.fade.x - shadow_csm.fade.y;
    if fade_span > 0.0 && depth >= shadow_csm.fade.y {
        visibility = mix(visibility, 1.0, clamp((depth - shadow_csm.fade.y) / fade_span, 0.0, 1.0));
    }
    return visibility;
}
