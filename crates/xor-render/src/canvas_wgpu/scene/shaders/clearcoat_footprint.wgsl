// 原normal Texture/Sampler/UV/physical tail上的有限16tap；没有额外统计绑定。
fn coat_texture_normal_variance(input: SceneOutput, material: MaterialParams,
    actual: CoatNormalResult, uv_dx: vec2<f32>, uv_dy: vec2<f32>
) -> f32 {
    // 同draw的uniform条件；CAD/零阈值/未用normal在任何新增采样前返回。
    if scene.viewport_origin.w == 0.0 || material.coat.w < 0.5 || !actual.uses_texture {
        return 0.0;
    }
    let extent = vec2<f32>(textureDimensions(coat_normal_texture, 0));
    if !normal_sampling_domain(uv_dx, uv_dy, extent, actual.frame, actual.normal) {
        return 0.0;
    }
    let uv = coat_slot_uv(input.uv, 2u);
    if !normal_sampling_finite2(uv) { return 0.0; }
    // 只缩小LOD梯度；不能把驻留scale乘进UV位置，改变原wrap/图像身份。
    let dx = uv_dx * coat_sampling.normal_scale * 0.25;
    let dy = uv_dy * coat_sampling.normal_scale * 0.25;
    if !normal_sampling_finite2(dx) || !normal_sampling_finite2(dy) { return 0.0; }
    let fallback = stable_normalize(actual.frame[2], vec3<f32>(0.0, 1.0, 0.0));
    var sum = 0.0;
    for (var y = 0u; y < 4u; y += 1u) {
        for (var x = 0u; x < 4u; x += 1u) {
            let offset = (vec2<f32>(f32(x), f32(y)) + vec2<f32>(0.5)) * 0.25 - vec2<f32>(0.5);
            let tap_uv = uv + uv_dx * offset.x + uv_dy * offset.y;
            if !normal_sampling_finite2(tap_uv) { return 0.0; }
            var mapped = textureSampleGrad(coat_normal_texture, coat_normal_sampler, tap_uv, dx, dy).xyz * 2.0 - 1.0;
            mapped = scaled_tangent_normal(mapped, material.coat.z);
            // 与中心运算结合顺序相同；常量方向的差值精确0，不由mean/dot产生假噪声。
            let combined = actual.frame[0] * mapped.x + actual.frame[1] * mapped.y + actual.frame[2] * mapped.z;
            if !normal_sampling_finite3(combined) { return 0.0; }
            let normal = stable_normalize(combined, fallback);
            let difference = normal - actual.normal;
            sum += dot(difference, difference);
        }
    }
    return normal_sampling_texture_variance(sum * 0.0625, scene.viewport_origin.w);
}
