// 法线方向的有界归一；零/被设备flush的分量不进入normalize未定义域。
fn stable_normalize(value: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let largest = max(abs(value.x), max(abs(value.y), abs(value.z)));
    if largest < bitcast<f32>(0x00800000u) { return fallback; }
    return normalize(value / largest);
}

// glTF normal.scale允许任意有限signed值，先共同缩放，避免XY乘法溢出。
fn scaled_tangent_normal(raw: vec3<f32>, scale: f32) -> vec3<f32> {
    let default_normal = vec3<f32>(0.0, 0.0, 1.0);
    if all(raw.xy == vec2<f32>(0.0)) || scale == 0.0 {
        if raw.z < 0.0 { return -default_normal; }
        return default_normal;
    }
    if raw.z == 0.0 {
        // 纯XY不依赖极小scale的乘积；保留原方向与scale符号。
        return stable_normalize(vec3<f32>(raw.xy * sign(scale), 0.0), default_normal);
    }
    // WGSL除法仅分母<=2^126有规定精度；此上界使scale/q<4且平方有界。
    let divisor = clamp(abs(scale), 1.0, bitcast<f32>(0x7e800000u));
    let value = vec3<f32>(raw.xy * (scale / divisor), raw.z / divisor);
    let signed_z = select(default_normal, -default_normal, raw.z < 0.0);
    return stable_normalize(value, signed_z);
}
