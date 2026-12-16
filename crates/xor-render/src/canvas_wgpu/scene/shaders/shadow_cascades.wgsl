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

// 3×3 双线性 PCF 覆盖 4×4 个不同纹素。合并重复权重后，每个纹素只读一次，
// 在实际纹素中心比较接收平面深度，避免低角度光下统一斜率补偿吞掉接触阴影。
fn cascade_plane_pcf(cascade: u32, uv: vec2<f32>, depth: f32, gradient: vec2<f32>) -> f32 {
    let size = f32(shadow_csm.counts.y);
    let last = vec2<i32>(i32(shadow_csm.counts.y) - 1);
    let center = uv * size - 0.5;
    let first = vec2<i32>(floor(center)) - 1;
    let phase = fract(center);
    let wx = vec4<f32>(1.0 - phase.x, 1.0, 1.0, phase.x);
    let wy = vec4<f32>(1.0 - phase.y, 1.0, 1.0, phase.y);
    let slope = gradient / size;
    var sum = 0.0;
    for (var y = 0; y < 4; y++) {
        var row = 0.0;
        for (var x = 0; x < 4; x++) {
            // 边缘重复取样时深度也使用同一中心。清屏深度 1 不可成为掠射遮挡物。
            let coord = clamp(first + vec2<i32>(x, y), vec2<i32>(0), last);
            let reference = min(1.0, depth + dot(vec2<f32>(coord) - center, slope));
            let stored = textureLoad(directional_shadow, coord, i32(cascade), 0);
            row += select(0.0, wx[x], reference <= stored);
        }
        sum += row * wy[y];
    }
    return sum / 9.0;
}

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
    let gradient = cascade_depth_gradient(shadow_csm.light_view_projections[cascade], normal);
    return cascade_plane_pcf(cascade, uv, ndc.z - bias.x * bias.y * bias.w, gradient);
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
