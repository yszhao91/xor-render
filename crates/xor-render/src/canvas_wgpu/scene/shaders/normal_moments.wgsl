// 原始单位法线一/二阶统计的小分散delta近似；不是GGX真实有限方差。
// flags: available=1、全源正z=2、全源负z=4、全源常量RGB=8，由冷配对票据证明。
fn normal_moment_finite(value: vec3<f32>) -> bool {
    return all(abs(value) <= vec3<f32>(bitcast<f32>(0x7f7fffffu)));
}

fn normal_moment_maximum(value: vec3<f32>) -> f32 {
    return max(abs(value.x), max(abs(value.y), abs(value.z)));
}

// 该量直接转换成E70的v_texture，联合核仍是min(2*(v_geom+v_texture),threshold²)。
// frame列必须来自实际surface_normal的同一次Mikk/导数框架，不假设正交或单位长度。
fn normal_moment_texture_variance(
    moment0: vec4<f32>, moment1: vec4<f32>, frame: mat3x3<f32>,
    actual_normal: vec3<f32>, signed_scale: f32, flags: u32,
    frame_uses_texture: bool, threshold: f32,
) -> f32 {
    let cap = threshold * threshold * 0.5;
    // 关闭/缺侧载/常量源/奇异导数基均保持原roughness；常量证明不由mip猜测。
    if threshold == 0.0 || (flags & 1u) == 0u || (flags & 8u) != 0u || !frame_uses_texture {
        return 0.0;
    }
    if signed_scale == 0.0 {
        // 全源同z符号才是精确常量；混合合法源保守cap，不拒绝作者scale。
        if (flags & 6u) != 0u { return 0.0; }
        return cap;
    }
    if !normal_moment_finite(moment0.xyz) || !normal_moment_finite(moment1.xyz)
        || !normal_moment_finite(vec3<f32>(moment0.w, moment1.w, signed_scale))
        || !normal_moment_finite(frame[0]) || !normal_moment_finite(frame[1])
        || !normal_moment_finite(frame[2]) || !normal_moment_finite(actual_normal) {
        return cap;
    }
    // 与原signed normal.scale一致的共同正尺度；分母<=2^126且scale/q<4。
    let divisor = clamp(abs(signed_scale), 1.0, bitcast<f32>(0x7e800000u));
    let weights = vec3<f32>(signed_scale / divisor, signed_scale / divisor, 1.0 / divisor);
    let raw_matrix = mat3x3<f32>(frame[0] * weights.x, frame[1] * weights.y, frame[2] * weights.z);
    let largest = max(normal_moment_maximum(raw_matrix[0]),
        max(normal_moment_maximum(raw_matrix[1]), normal_moment_maximum(raw_matrix[2])));
    if largest < bitcast<f32>(0x00800000u) { return cap; }
    let matrix = raw_matrix * (1.0 / largest);
    let q = mat3x3<f32>(
        vec3<f32>(moment0.w, moment1.y, moment1.z),
        vec3<f32>(moment1.y, moment1.x, moment1.w),
        vec3<f32>(moment1.z, moment1.w, 1.0 - moment0.w - moment1.x));
    let mean = matrix * moment0.xyz;
    let second = matrix * q * transpose(matrix);
    let mean_squared = dot(mean, mean);
    let energy = second[0].x + second[1].y + second[2].z;
    if !(mean_squared > 0.0) || !(energy > 0.0)
        || !normal_moment_finite(vec3<f32>(mean_squared, energy, second[0].x)) {
        return cap;
    }
    // R²>=.25是Xor的窄分布工程门，不能冒称Jacobian对宽分布精确。
    if mean_squared < energy * 0.25 { return cap; }
    let unit_mean = mean * inverseSqrt(mean_squared);
    let projected = dot(unit_mean, second * unit_mean);
    let transverse = energy - projected;

    // 输入二阶分量均由冷RNE编码：[-1,1]最大绝对half误差δ=2^-12；Qzz误差为2δ。
    // 双线性/三线性是凸组合，保留这个编码界；另计实际f32代数的有限操作误差。
    let delta = 0.000244140625;
    let arithmetic = 0.000003814697265625; // 32*f32::EPSILON，不是GPU图像容差。
    let c0 = matrix[0]; let c1 = matrix[1]; let c2 = matrix[2];
    let p0 = c0 - unit_mean * dot(unit_mean, c0);
    let p1 = c1 - unit_mean * dot(unit_mean, c1);
    let p2 = c2 - unit_mean * dot(unit_mean, c2);
    let transverse_error = delta * (abs(dot(c0, p0)) + abs(dot(c1, p1))
        + 2.0 * abs(dot(c2, p2))
        + 2.0 * (abs(dot(c0, p1)) + abs(dot(c0, p2)) + abs(dot(c1, p2))))
        + arithmetic * (abs(energy) + abs(projected));
    let mean_error = delta * (abs(c0) + abs(c1) + abs(c2));
    let mean_error_squared = dot(mean_error, mean_error);
    let mean_error_length = sqrt(mean_error_squared);
    let trace_error = delta * (dot(c0, c0) + dot(c1, c1) + 2.0 * dot(c2, c2)
        + 2.0 * (abs(dot(c0, c1)) + abs(dot(c0, c2)) + abs(dot(c1, c2))))
        + 2.0 * sqrt(mean_squared) * mean_error_length + mean_error_squared
        + arithmetic * (energy + mean_squared);
    // 编码误差范围内的微小非PSD不制造假高光；超界或不相干输入只给有界cap。
    if transverse < -transverse_error || mean_squared > energy + trace_error { return cap; }
    let angular = select(0.0, transverse / mean_squared, transverse > transverse_error);
    let normal_length = normal_moment_maximum(actual_normal);
    if normal_length < bitcast<f32>(0x00800000u) { return cap; }
    let unit_actual = normalize(actual_normal / normal_length);
    let center_bias = 2.0 * (1.0 - clamp(dot(unit_actual, unit_mean), -1.0, 1.0));
    let minimum_mean_length = sqrt(mean_squared) - mean_error_length;
    if !(minimum_mean_length > 0.0) { return cap; }
    let center_error = 4.0 * mean_error_squared / (minimum_mean_length * minimum_mean_length)
        + arithmetic;
    // 原RGB mip中心保留；只有half可解释的中心误差归零，真实方向偏差仍计入小角核。
    let bias = select(0.0, center_bias, center_bias > center_error);
    let angular_total = angular + bias;
    if !normal_moment_finite(vec3<f32>(angular_total, transverse_error, center_error)) { return cap; }
    return 0.5 * min(max(angular_total, 0.0), threshold * threshold);
}
