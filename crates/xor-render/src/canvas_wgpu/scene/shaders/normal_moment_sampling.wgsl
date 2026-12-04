// 仅GeometricAndTexture材质族有这两个实际绑定，旧mode不增加资源或声明。
@group(1) @binding(12) var normal_mean_qxx_texture: texture_2d<f32>;
@group(1) @binding(13) var normal_qyy_cross_texture: texture_2d<f32>;

fn surface_texture_normal_variance(input: SceneOutput, material: MaterialParams,
    actual: SurfaceNormalResult, uv_dx: vec2<f32>, uv_dy: vec2<f32>
) -> f32 {
    // 全局CAD/关闭为精确0；缺侧载/未用normal也是同一draw的uniform条件。
    if scene.viewport_origin.w == 0.0 || (material_sampling.stats_flags & 1u) == 0u
        || material.flags.z < 0.5 || !actual.uses_texture { return 0.0; }
    // 与实际normal相同UV/gradient/采样器/physical tail，不能用MR/AO的坐标或全源梯度。
    let uv = slot_uv(input.uv, 1u);
    let dx = uv_dx * material_sampling.scale_01.zw;
    let dy = uv_dy * material_sampling.scale_01.zw;
    let moment0 = textureSampleGrad(normal_mean_qxx_texture, normal_sampler, uv, dx, dy);
    let moment1 = textureSampleGrad(normal_qyy_cross_texture, normal_sampler, uv, dx, dy);
    return normal_moment_texture_variance(moment0, moment1, actual.frame, actual.normal,
        material.pbr.w, material_sampling.stats_flags, actual.uses_texture, scene.viewport_origin.w);
}
