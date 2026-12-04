// 仅GeometricAndTexture材质族有这两个实际绑定，旧mode不增加资源或声明。
@group(1) @binding(21) var coat_mean_qxx_texture: texture_2d<f32>;
@group(1) @binding(22) var coat_qyy_cross_texture: texture_2d<f32>;

fn coat_texture_normal_variance(input: SceneOutput, material: MaterialParams,
    actual: CoatNormalResult, uv_dx: vec2<f32>, uv_dy: vec2<f32>
) -> f32 {
    // 全局CAD/关闭为精确0；缺侧载/未用normal也是同一draw的uniform条件。
    if scene.viewport_origin.w == 0.0 || (coat_sampling.stats_flags & 1u) == 0u
        || material.coat.w < 0.5 || !actual.uses_texture { return 0.0; }
    // 与实际normal相同UV/gradient/采样器/physical tail，不能用MR/AO的坐标或全源梯度。
    let uv = coat_slot_uv(input.uv, 2u);
    let dx = uv_dx * coat_sampling.normal_scale;
    let dy = uv_dy * coat_sampling.normal_scale;
    let moment0 = textureSampleGrad(coat_mean_qxx_texture, coat_normal_sampler, uv, dx, dy);
    let moment1 = textureSampleGrad(coat_qyy_cross_texture, coat_normal_sampler, uv, dx, dy);
    return normal_moment_texture_variance(moment0, moment1, actual.frame, actual.normal,
        material.coat.z, coat_sampling.stats_flags, actual.uses_texture, scene.viewport_origin.w);
}
