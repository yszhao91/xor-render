// MikkTSpace基在顶点单位化后独立插值；映射方向和最终基组合分别安全归一化。
fn surface_normal(input: SceneOutput, material: MaterialParams, front: bool, uv_dx: vec2<f32>, uv_dy: vec2<f32>, world_dx: vec3<f32>, world_dy: vec3<f32>) -> vec3<f32> {
    // 在分支前采样保持导数处于一致控制流；无normal纹理时不使用RGBA8近似中性值。
    var mapped = textureSampleGrad(normal_texture, normal_sampler, slot_uv(input.uv, 1u),
        uv_dx * material_sampling.scale_01.zw, uv_dy * material_sampling.scale_01.zw).xyz * 2.0 - 1.0;
    mapped = scaled_tangent_normal(mapped, material.pbr.w);
    var normal = input.normal;
    if material.flags.y > 0.5 && !front {
        // glTF双面合同只反转N，T/B保留原表面参数化方向。
        normal = -normal;
    }
    if material.flags.z < 0.5 {
        return stable_normalize(normal, vec3<f32>(0.0, 1.0, 0.0));
    }
    if material_sampling.coordinates[1].normal_frame != 0u {
        let n = stable_normalize(normal, vec3<f32>(0.0, 1.0, 0.0));
        // 用联合正尺度归一化导数，不除det、不按绝对世界/UV尺度猜退化。
        let world_scale = max(max(max(abs(world_dx.x), abs(world_dx.y)), abs(world_dx.z)),
            max(max(abs(world_dy.x), abs(world_dy.y)), abs(world_dy.z)));
        let uv_scale = max(max(abs(uv_dx.x), abs(uv_dx.y)), max(abs(uv_dy.x), abs(uv_dy.y)));
        if world_scale == 0.0 || uv_scale == 0.0 { return n; }
        let px = world_dx / world_scale; let py = world_dy / world_scale;
        let ux = uv_dx / uv_scale; let uy = uv_dy / uv_scale;
        let determinant = ux.x * uy.y - ux.y * uy.x;
        // 零scale/真正奇异UV没有可定义的法线参数化，确定退回几何N。
        if determinant == 0.0 { return n; }
        let orientation = select(-1.0, 1.0, determinant > 0.0);
        let raw_t = (px * uy.y - py * ux.y) * orientation;
        let raw_b = (py * ux.x - px * uy.x) * orientation;
        let orthogonal_t = raw_t - n * dot(n, raw_t);
        if max(max(abs(orthogonal_t.x), abs(orthogonal_t.y)), abs(orthogonal_t.z)) == 0.0 { return n; }
        let t = stable_normalize(orthogonal_t, n);
        let b = cross(n, t) * select(-1.0, 1.0, dot(cross(n, t), raw_b) >= 0.0);
        return stable_normalize(t * mapped.x + b * mapped.y + n * mapped.z, n);
    }
    return stable_normalize(input.tangent.xyz * mapped.x + input.bitangent * mapped.y + normal * mapped.z,
        stable_normalize(normal, vec3<f32>(0.0, 1.0, 0.0)));
}
