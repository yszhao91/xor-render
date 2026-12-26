// 稳定空间哈希；各view在分支/discard之前取得其真实局部坐标quad导数。
// 数学尺度插值按Wyman/McGuire CDF校正；随机角点采用整数PCG，不用sin浮点hash。
fn coverage_pcg(value: u32) -> u32 {
    let state = value * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}
fn coverage_grid_hash(cell: vec3<i32>, level: i32, seed: vec2<u32>) -> f32 {
    let p = bitcast<vec3<u32>>(cell);
    var h = coverage_pcg(p.x ^ seed.x);
    h = coverage_pcg(h ^ p.y ^ seed.y);
    h = coverage_pcg(h ^ p.z ^ bitcast<u32>(level));
    // 恰好可表示的24bit均匀值[0,1)，不要+.5使最大值舍入为1。
    return f32(h >> 8u) * (1.0 / 16777216.0);
}
fn coverage_uniform_cdf(value: f32, blend: f32) -> f32 {
    let a = min(blend, 1.0 - blend);
    let b = 1.0 - a;
    if a == 0.0 { return value; }
    if value < a { return value * value / (2.0 * a * b); }
    if value < b { return (value - 0.5 * a) / b; }
    let tail = 1.0 - value;
    return 1.0 - tail * tail / (2.0 * a * b);
}
fn coverage_hash_threshold(local: vec3<f32>, local_dx: vec3<f32>,
                           local_dy: vec3<f32>, seed: vec2<u32>) -> f32 {
    // 冷资格约束局部位置≤65536m；scale≤2^14使整数cell转换始终有界。
    let footprint = max(max(length(local_dx), length(local_dy)), 0.000001);
    let log_scale = clamp(-log2(footprint), -16.0, 14.0);
    let level = i32(floor(log_scale));
    let blend = fract(log_scale);
    let scale = exp2(f32(level));
    let low = coverage_grid_hash(vec3<i32>(floor(local * scale)), level, seed);
    if blend == 0.0 { return low; }
    let high = coverage_grid_hash(vec3<i32>(floor(local * scale * 2.0)), level + 1, seed);
    let mixed = mix(low, high, blend);
    return clamp(coverage_uniform_cdf(mixed, blend), 0.0, 1.0 - 1.0 / 16777216.0);
}
// 概率已经烤过材质原factor，不能再乘base_color.a。可变vertex/instance alpha冷拒绝。
fn material_coverage_opacity(material: MaterialParams, sampled: vec4<f32>, vertex_alpha: f32) -> f32 {
    if material.coverage.x == 1u { return sampled.a; }
    return material_mask_opacity(material, sampled, vertex_alpha);
}
// RGB在真实GPU纹理过滤后才除概率；不是Blend预乘混合，不二次改变材质反射率。
fn material_coverage_color(material: MaterialParams, sampled: vec4<f32>) -> vec3<f32> {
    if material.coverage.x != 1u { return sampled.rgb; }
    if sampled.a == 0.0 { return vec3<f32>(0.0); }
    return sampled.rgb / sampled.a;
}
fn apply_material_coverage(material: MaterialParams, probability: f32, local: vec3<f32>,
                           local_dx: vec3<f32>, local_dy: vec3<f32>, seed: vec2<u32>) {
    if material.coverage.x == 1u {
        // 阈值属于 [0,1)。完全覆盖和完全透明的纹素无需计算两级空间散列。
        if probability >= 1.0 { return; }
        if probability <= 0.0 { discard; return; }
        if probability <= coverage_hash_threshold(local, local_dx, local_dy, seed) { discard; }
    } else if hard_mask_discards(probability, material.flags.w) { discard; }
}
