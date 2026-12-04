// 统计与实际normal map共用同一次frame；Mikk列不可重新正交化或分别单位化。
struct SurfaceNormalFrame {
    columns: mat3x3<f32>, fallback: vec3<f32>, uses_texture: bool,
}
struct SurfaceNormalResult {
    normal: vec3<f32>, frame: mat3x3<f32>, uses_texture: bool,
}

fn surface_normal_frame(input: SceneOutput, material: MaterialParams, front: bool,
    uv_dx: vec2<f32>, uv_dy: vec2<f32>, world_dx: vec3<f32>, world_dy: vec3<f32>
) -> SurfaceNormalFrame {
    var normal = input.normal;
    if material.flags.y > 0.5 && !front { normal = -normal; }
    let n = stable_normalize(normal, vec3<f32>(0.0, 1.0, 0.0));
    let unused = SurfaceNormalFrame(mat3x3<f32>(vec3<f32>(0.0), vec3<f32>(0.0), n), n, false);
    if material.flags.z < 0.5 { return unused; }
    if material_sampling.coordinates[1].normal_frame == 0u {
        return SurfaceNormalFrame(mat3x3<f32>(input.tangent.xyz, input.bitangent, normal), n, true);
    }
    // 完整复用E64的尺度稳定导数基；奇异UV正常退回N，不伪造统计方向。
    let world_scale = max(max(max(abs(world_dx.x), abs(world_dx.y)), abs(world_dx.z)),
        max(max(abs(world_dy.x), abs(world_dy.y)), abs(world_dy.z)));
    let uv_scale = max(max(abs(uv_dx.x), abs(uv_dx.y)), max(abs(uv_dy.x), abs(uv_dy.y)));
    if world_scale == 0.0 || uv_scale == 0.0 { return unused; }
    let px = world_dx / world_scale; let py = world_dy / world_scale;
    let ux = uv_dx / uv_scale; let uy = uv_dy / uv_scale;
    let determinant = ux.x * uy.y - ux.y * uy.x;
    if determinant == 0.0 { return unused; }
    let orientation = select(-1.0, 1.0, determinant > 0.0);
    let raw_t = (px * uy.y - py * ux.y) * orientation;
    let raw_b = (py * ux.x - px * uy.x) * orientation;
    let orthogonal_t = raw_t - n * dot(n, raw_t);
    if max(max(abs(orthogonal_t.x), abs(orthogonal_t.y)), abs(orthogonal_t.z)) == 0.0 {
        return unused;
    }
    let t = stable_normalize(orthogonal_t, n);
    let b = cross(n, t) * select(-1.0, 1.0, dot(cross(n, t), raw_b) >= 0.0);
    return SurfaceNormalFrame(mat3x3<f32>(t, b, n), n, true);
}

fn surface_normal_and_frame(input: SceneOutput, material: MaterialParams, front: bool,
    uv_dx: vec2<f32>, uv_dy: vec2<f32>, world_dx: vec3<f32>, world_dy: vec3<f32>
) -> SurfaceNormalResult {
    // actualRGBA/BC7 normal与旧路线采样和scale顺序一致，额外统计不改变作者法线方向。
    var mapped = textureSampleGrad(normal_texture, normal_sampler, slot_uv(input.uv, 1u),
        uv_dx * material_sampling.scale_01.zw, uv_dy * material_sampling.scale_01.zw).xyz * 2.0 - 1.0;
    mapped = scaled_tangent_normal(mapped, material.pbr.w);
    let frame = surface_normal_frame(input, material, front, uv_dx, uv_dy, world_dx, world_dy);
    if !frame.uses_texture { return SurfaceNormalResult(frame.fallback, frame.columns, false); }
    // 同旧sum的运算结合顺序；不把旧Mikk改为新的matmul/FMA误差来源。
    let combined = frame.columns[0] * mapped.x + frame.columns[1] * mapped.y + frame.columns[2] * mapped.z;
    return SurfaceNormalResult(stable_normalize(combined, frame.fallback), frame.columns, true);
}
